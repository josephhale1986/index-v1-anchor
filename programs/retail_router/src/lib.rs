use anchor_lang::prelude::*;
use anchor_lang::solana_program::{
    instruction::{AccountMeta, Instruction},
    program::invoke_signed,
};
use anchor_spl::token::{self, Mint, Token, TokenAccount, TransferChecked};

declare_id!("6Jj9Z2madU27MEi3rxt9kbHWLnmk66u6rkQwqpR3nhgU");

const ALLOCATION_CYCLE: u64 = 20;
const JITOSOL_UNITS_PER_CYCLE: u64 = 10;
const HTTPS_UNITS_PER_CYCLE: u64 = 5;
const HAIL_UNITS_PER_CYCLE: u64 = 4;
const LIQUIDITY_UNITS_PER_CYCLE: u64 = 1;
const USDC_DECIMALS: u8 = 6;
const LIQUIDITY_THRESHOLD: u64 = 25_000_000;
const ADAPTER_EXECUTE_SWAP_DISCRIMINATOR: [u8; 8] = [56, 182, 124, 215, 155, 140, 157, 102];

#[program]
pub mod retail_router {
    use super::*;

    pub fn initialize_router(ctx: Context<InitializeRouter>) -> Result<()> {
        validate_v1_bindings(&ctx)?;
        validate_adapter_bindings(&ctx)?;

        let config = &mut ctx.accounts.config;
        config.admin = ctx.accounts.admin.key();
        config.usdc_mint = ctx.accounts.usdc_mint.key();
        config.reserve_usdc = ctx.accounts.reserve_usdc.key();
        config.index_core_program = ctx.accounts.index_core_program.key();
        config.v1_config = ctx.accounts.v1_config.key();
        config.index_mint = ctx.accounts.index_mint.key();
        config.jitosol_mint = ctx.accounts.jitosol_mint.key();
        config.https_mint = ctx.accounts.https_mint.key();
        config.hail_mint = ctx.accounts.hail_mint.key();
        config.vault_jitosol = ctx.accounts.vault_jitosol.key();
        config.vault_https = ctx.accounts.vault_https.key();
        config.vault_hail = ctx.accounts.vault_hail.key();
        config.adapter_program = ctx.accounts.adapter_program.key();
        config.adapter_pool_authority = ctx.accounts.adapter_pool_authority.key();
        config.pool_jitosol_usdc = ctx.accounts.pool_jitosol_usdc.key();
        config.pool_jitosol_output = ctx.accounts.pool_jitosol_output.key();
        config.pool_https_usdc = ctx.accounts.pool_https_usdc.key();
        config.pool_https_output = ctx.accounts.pool_https_output.key();
        config.pool_hail_usdc = ctx.accounts.pool_hail_usdc.key();
        config.pool_hail_output = ctx.accounts.pool_hail_output.key();
        config.accounted_undeployed_usdc = 0;
        config.eligible_batches = 0;
        config.paused = false;
        config.config_bump = ctx.bumps.config;
        config.reserve_bump = ctx.bumps.reserve_usdc;

        emit!(RouterInitialized {
            admin: config.admin,
            usdc_mint: config.usdc_mint,
            v1_config: config.v1_config,
            adapter_program: config.adapter_program,
            reserve_usdc: config.reserve_usdc,
        });
        Ok(())
    }

    pub fn set_retail_paused(ctx: Context<SetRetailPaused>, paused: bool) -> Result<()> {
        ctx.accounts.config.paused = paused;
        emit!(RetailPauseChanged { paused });
        Ok(())
    }

    pub fn retail_mint(ctx: Context<RetailMint>, args: RetailMintArgs) -> Result<()> {
        super::process_retail_mint(ctx, Box::new(args))
    }
}

#[inline(never)]
fn process_retail_mint(mut ctx: Context<RetailMint>, args: Box<RetailMintArgs>) -> Result<()> {
    validate_retail_bindings(&ctx)?;
    require!(!ctx.accounts.config.paused, RouterError::RetailMintPaused);
    require!(args.gross_usdc > 0, RouterError::ZeroAmount);
    require!(args.requested_index_amount > 0, RouterError::ZeroAmount);
    require!(args.min_index_out > 0, RouterError::ZeroMinimumOutput);
    require!(args.min_jitosol_out > 0, RouterError::ZeroMinimumOutput);
    require!(args.min_https_out > 0, RouterError::ZeroMinimumOutput);
    require!(args.min_hail_out > 0, RouterError::ZeroMinimumOutput);

    let now = Clock::get()?.unix_timestamp;
    require!(
        now <= args.deadline_unix_timestamp,
        RouterError::ExpiredDeadline
    );

    let allocation = allocate_gross(args.gross_usdc)?;
    require!(allocation.liquidity_fund > 0, RouterError::AmountTooSmall);
    require!(allocation.jitosol > 0, RouterError::AmountTooSmall);
    require!(allocation.https > 0, RouterError::AmountTooSmall);
    require!(allocation.hail > 0, RouterError::AmountTooSmall);
    require!(
        allocation.jitosol <= args.max_jitosol_usdc,
        RouterError::LegInputExceeded
    );
    require!(
        allocation.https <= args.max_https_usdc,
        RouterError::LegInputExceeded
    );
    require!(
        allocation.hail <= args.max_hail_usdc,
        RouterError::LegInputExceeded
    );

    let index_before = ctx.accounts.user_index.amount;

    let (jitosol_spent, jitosol_received) = execute_jitosol_leg(
        &mut ctx,
        allocation.jitosol,
        args.min_jitosol_out,
        args.jitosol_mode,
    )?;
    validate_leg(
        jitosol_spent,
        jitosol_received,
        allocation.jitosol,
        args.max_jitosol_usdc,
        args.min_jitosol_out,
    )?;

    let (https_spent, https_received) = execute_https_leg(
        &mut ctx,
        allocation.https,
        args.min_https_out,
        args.https_mode,
    )?;
    validate_leg(
        https_spent,
        https_received,
        allocation.https,
        args.max_https_usdc,
        args.min_https_out,
    )?;

    let (hail_spent, hail_received) =
        execute_hail_leg(&mut ctx, allocation.hail, args.min_hail_out, args.hail_mode)?;
    validate_leg(
        hail_spent,
        hail_received,
        allocation.hail,
        args.max_hail_usdc,
        args.min_hail_out,
    )?;

    let v1_result = execute_v1_mint(
        &mut ctx,
        args.requested_index_amount,
        args.min_index_out,
        index_before,
        [jitosol_received, https_received, hail_received],
    )?;

    transfer_reserve(&ctx, allocation.liquidity_fund)?;

    let old_eligible = ctx.accounts.config.eligible_batches;
    let new_accounted = ctx
        .accounts
        .config
        .accounted_undeployed_usdc
        .checked_add(allocation.liquidity_fund)
        .ok_or(RouterError::MathOverflow)?;
    let new_eligible = new_accounted / LIQUIDITY_THRESHOLD;
    ctx.accounts.config.accounted_undeployed_usdc = new_accounted;
    ctx.accounts.config.eligible_batches = new_eligible;

    if new_eligible != old_eligible {
        emit!(LiquidityEligibilityChanged {
            accounted_undeployed_usdc: new_accounted,
            eligible_batches: new_eligible,
            remainder_usdc: new_accounted % LIQUIDITY_THRESHOLD,
        });
    }

    emit!(RetailMintCompleted {
        user: ctx.accounts.user.key(),
        gross_usdc: args.gross_usdc,
        jitosol_usdc_spent: jitosol_spent,
        https_usdc_spent: https_spent,
        hail_usdc_spent: hail_spent,
        liquidity_fund_contribution: allocation.liquidity_fund,
        jitosol_acquired: jitosol_received,
        https_acquired: https_received,
        hail_acquired: hail_received,
        jitosol_deposited: v1_result.required[0],
        https_deposited: v1_result.required[1],
        hail_deposited: v1_result.required[2],
        index_received: v1_result.index_received,
        accounted_undeployed_usdc: new_accounted,
        eligible_batches: new_eligible,
    });
    Ok(())
}

struct V1MintResult {
    index_received: u64,
    required: [u64; 3],
}

#[inline(never)]
fn execute_v1_mint(
    ctx: &mut Context<RetailMint>,
    requested_index_amount: u64,
    min_index_out: u64,
    index_before: u64,
    freshly_received: [u64; 3],
) -> Result<V1MintResult> {
    // Reload immediately before calculating V1's quantity requirements. V1 remains
    // final authority and recalculates the same values inside its own CPI.
    ctx.accounts.index_mint.reload()?;
    ctx.accounts.vault_jitosol.reload()?;
    ctx.accounts.vault_https.reload()?;
    ctx.accounts.vault_hail.reload()?;
    let supply = ctx.accounts.index_mint.supply;
    require!(supply > 0, RouterError::ZeroV1Supply);

    let required = [
        mul_div_ceil(
            requested_index_amount,
            ctx.accounts.vault_jitosol.amount,
            supply,
        )?,
        mul_div_ceil(
            requested_index_amount,
            ctx.accounts.vault_https.amount,
            supply,
        )?,
        mul_div_ceil(
            requested_index_amount,
            ctx.accounts.vault_hail.amount,
            supply,
        )?,
    ];
    for (received, needed) in freshly_received.into_iter().zip(required) {
        require!(needed > 0, RouterError::V1RequirementRoundsToZero);
        require!(received >= needed, RouterError::InsufficientFreshBacking);
    }
    require!(
        ctx.accounts.user_jitosol.amount >= required[0],
        RouterError::InsufficientFreshBacking
    );
    require!(
        ctx.accounts.user_https.amount >= required[1],
        RouterError::InsufficientFreshBacking
    );
    require!(
        ctx.accounts.user_hail.amount >= required[2],
        RouterError::InsufficientFreshBacking
    );

    let cpi_accounts = index_core::cpi::accounts::MintInKind {
        user: ctx.accounts.user.to_account_info(),
        config: ctx.accounts.v1_config.to_account_info(),
        index_mint: ctx.accounts.index_mint.to_account_info(),
        jitosol_mint: ctx.accounts.jitosol_mint.to_account_info(),
        https_mint: ctx.accounts.https_mint.to_account_info(),
        hail_mint: ctx.accounts.hail_mint.to_account_info(),
        user_jitosol: ctx.accounts.user_jitosol.to_account_info(),
        user_https: ctx.accounts.user_https.to_account_info(),
        user_hail: ctx.accounts.user_hail.to_account_info(),
        user_index: ctx.accounts.user_index.to_account_info(),
        vault_jitosol: ctx.accounts.vault_jitosol.to_account_info(),
        vault_https: ctx.accounts.vault_https.to_account_info(),
        vault_hail: ctx.accounts.vault_hail.to_account_info(),
        token_program: ctx.accounts.token_program.to_account_info(),
    };
    index_core::cpi::mint_in_kind(
        CpiContext::new(ctx.accounts.index_core_program.key(), cpi_accounts),
        requested_index_amount,
    )?;

    ctx.accounts.user_index.reload()?;
    let index_received = ctx
        .accounts
        .user_index
        .amount
        .checked_sub(index_before)
        .ok_or(RouterError::InvalidBalanceDelta)?;
    require!(
        index_received >= min_index_out,
        RouterError::FinalIndexSlippage
    );
    require!(
        index_received == requested_index_amount,
        RouterError::UnexpectedIndexDelta
    );
    Ok(V1MintResult {
        index_received,
        required,
    })
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug)]
pub struct RetailMintArgs {
    pub gross_usdc: u64,
    pub requested_index_amount: u64,
    pub min_index_out: u64,
    pub max_jitosol_usdc: u64,
    pub max_https_usdc: u64,
    pub max_hail_usdc: u64,
    pub min_jitosol_out: u64,
    pub min_https_out: u64,
    pub min_hail_out: u64,
    pub deadline_unix_timestamp: i64,
    pub jitosol_mode: u8,
    pub https_mode: u8,
    pub hail_mode: u8,
}

#[derive(Accounts)]
pub struct InitializeRouter<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,
    #[account(init, payer = admin, space = 8 + RouterConfig::INIT_SPACE, seeds = [b"router-config"], bump)]
    pub config: Box<Account<'info, RouterConfig>>,
    #[account(constraint = usdc_mint.decimals == USDC_DECIMALS @ RouterError::InvalidUsdcDecimals)]
    pub usdc_mint: Box<Account<'info, Mint>>,
    #[account(
        init,
        payer = admin,
        token::mint = usdc_mint,
        token::authority = reserve_usdc,
        seeds = [b"liquidity-reserve", config.key().as_ref()],
        bump,
    )]
    pub reserve_usdc: Box<Account<'info, TokenAccount>>,

    pub index_core_program: Program<'info, index_core::program::IndexCore>,
    pub v1_config: Box<Account<'info, index_core::IndexConfig>>,
    pub index_mint: Box<Account<'info, Mint>>,
    pub jitosol_mint: Box<Account<'info, Mint>>,
    pub https_mint: Box<Account<'info, Mint>>,
    pub hail_mint: Box<Account<'info, Mint>>,
    pub vault_jitosol: Box<Account<'info, TokenAccount>>,
    pub vault_https: Box<Account<'info, TokenAccount>>,
    pub vault_hail: Box<Account<'info, TokenAccount>>,

    /// CHECK: Executable and immutable allowlist identity are validated and stored.
    #[account(executable)]
    pub adapter_program: UncheckedAccount<'info>,
    /// CHECK: Must be the adapter program's canonical pool-authority PDA.
    pub adapter_pool_authority: UncheckedAccount<'info>,
    #[account(token::mint = usdc_mint, token::authority = adapter_pool_authority)]
    pub pool_jitosol_usdc: Box<Account<'info, TokenAccount>>,
    #[account(token::mint = jitosol_mint, token::authority = adapter_pool_authority)]
    pub pool_jitosol_output: Box<Account<'info, TokenAccount>>,
    #[account(token::mint = usdc_mint, token::authority = adapter_pool_authority)]
    pub pool_https_usdc: Box<Account<'info, TokenAccount>>,
    #[account(token::mint = https_mint, token::authority = adapter_pool_authority)]
    pub pool_https_output: Box<Account<'info, TokenAccount>>,
    #[account(token::mint = usdc_mint, token::authority = adapter_pool_authority)]
    pub pool_hail_usdc: Box<Account<'info, TokenAccount>>,
    #[account(token::mint = hail_mint, token::authority = adapter_pool_authority)]
    pub pool_hail_output: Box<Account<'info, TokenAccount>>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
    pub rent: Sysvar<'info, Rent>,
}

#[derive(Accounts)]
pub struct SetRetailPaused<'info> {
    pub admin: Signer<'info>,
    #[account(mut, seeds = [b"router-config"], bump = config.config_bump, has_one = admin)]
    pub config: Account<'info, RouterConfig>,
}

#[derive(Accounts)]
pub struct RetailMint<'info> {
    #[account(mut)]
    pub user: Signer<'info>,
    #[account(
        mut,
        seeds = [b"router-config"],
        bump = config.config_bump,
    )]
    pub config: Box<Account<'info, RouterConfig>>,

    #[account(mut, token::mint = usdc_mint, token::authority = user)]
    pub user_usdc: Box<Account<'info, TokenAccount>>,
    #[account(mut, constraint = reserve_usdc.key() != user_usdc.key() @ RouterError::AliasedAccount)]
    pub reserve_usdc: Box<Account<'info, TokenAccount>>,

    pub index_core_program: Program<'info, index_core::program::IndexCore>,
    pub v1_config: Box<Account<'info, index_core::IndexConfig>>,
    #[account(mut)]
    pub index_mint: Box<Account<'info, Mint>>,
    pub usdc_mint: Box<Account<'info, Mint>>,
    pub jitosol_mint: Box<Account<'info, Mint>>,
    pub https_mint: Box<Account<'info, Mint>>,
    pub hail_mint: Box<Account<'info, Mint>>,

    #[account(mut, token::mint = index_mint, token::authority = user)]
    pub user_index: Box<Account<'info, TokenAccount>>,
    #[account(mut, token::mint = jitosol_mint, token::authority = user)]
    pub user_jitosol: Box<Account<'info, TokenAccount>>,
    #[account(mut, token::mint = https_mint, token::authority = user)]
    pub user_https: Box<Account<'info, TokenAccount>>,
    #[account(mut, token::mint = hail_mint, token::authority = user)]
    pub user_hail: Box<Account<'info, TokenAccount>>,

    #[account(mut)]
    pub vault_jitosol: Box<Account<'info, TokenAccount>>,
    #[account(mut)]
    pub vault_https: Box<Account<'info, TokenAccount>>,
    #[account(mut)]
    pub vault_hail: Box<Account<'info, TokenAccount>>,

    /// CHECK: Address is immutable in config and account must remain executable.
    #[account(executable)]
    pub adapter_program: UncheckedAccount<'info>,
    /// CHECK: Immutable canonical adapter PDA stored in config.
    pub adapter_pool_authority: UncheckedAccount<'info>,
    // These six immutable addresses were fully token-validated at initialization.
    // Rechecking their fixed mint/authority relationships here is redundant because
    // legacy SPL token account mint and owner fields cannot be changed after creation.
    /// CHECK: Exact immutable address was token-validated during initialization; adapter revalidates it.
    #[account(mut)]
    pub pool_jitosol_usdc: UncheckedAccount<'info>,
    /// CHECK: Exact immutable address was token-validated during initialization; adapter revalidates it.
    #[account(mut)]
    pub pool_jitosol_output: UncheckedAccount<'info>,
    /// CHECK: Exact immutable address was token-validated during initialization; adapter revalidates it.
    #[account(mut)]
    pub pool_https_usdc: UncheckedAccount<'info>,
    /// CHECK: Exact immutable address was token-validated during initialization; adapter revalidates it.
    #[account(mut)]
    pub pool_https_output: UncheckedAccount<'info>,
    /// CHECK: Exact immutable address was token-validated during initialization; adapter revalidates it.
    #[account(mut)]
    pub pool_hail_usdc: UncheckedAccount<'info>,
    /// CHECK: Exact immutable address was token-validated during initialization; adapter revalidates it.
    #[account(mut)]
    pub pool_hail_output: UncheckedAccount<'info>,

    pub token_program: Program<'info, Token>,
}

#[account]
#[derive(InitSpace)]
pub struct RouterConfig {
    pub admin: Pubkey,
    pub usdc_mint: Pubkey,
    pub reserve_usdc: Pubkey,
    pub index_core_program: Pubkey,
    pub v1_config: Pubkey,
    pub index_mint: Pubkey,
    pub jitosol_mint: Pubkey,
    pub https_mint: Pubkey,
    pub hail_mint: Pubkey,
    pub vault_jitosol: Pubkey,
    pub vault_https: Pubkey,
    pub vault_hail: Pubkey,
    pub adapter_program: Pubkey,
    pub adapter_pool_authority: Pubkey,
    pub pool_jitosol_usdc: Pubkey,
    pub pool_jitosol_output: Pubkey,
    pub pool_https_usdc: Pubkey,
    pub pool_https_output: Pubkey,
    pub pool_hail_usdc: Pubkey,
    pub pool_hail_output: Pubkey,
    pub accounted_undeployed_usdc: u64,
    pub eligible_batches: u64,
    pub paused: bool,
    pub config_bump: u8,
    pub reserve_bump: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct GrossAllocation {
    jitosol: u64,
    https: u64,
    hail: u64,
    liquidity_fund: u64,
}

#[derive(AnchorSerialize)]
struct AdapterInstructionArgs {
    input_amount: u64,
    quoted_output: u64,
    mode: u8,
}

fn allocate_gross(gross: u64) -> Result<GrossAllocation> {
    require!(gross > 0, RouterError::ZeroAmount);
    let cycles = gross / ALLOCATION_CYCLE;
    let remainder = gross % ALLOCATION_CYCLE;

    let jitosol_remainder = remainder.min(JITOSOL_UNITS_PER_CYCLE);
    let after_jitosol = remainder.saturating_sub(JITOSOL_UNITS_PER_CYCLE);
    let https_remainder = after_jitosol.min(HTTPS_UNITS_PER_CYCLE);
    let after_https = after_jitosol.saturating_sub(HTTPS_UNITS_PER_CYCLE);
    let hail_remainder = after_https.min(HAIL_UNITS_PER_CYCLE);

    let jitosol = cycles
        .checked_mul(JITOSOL_UNITS_PER_CYCLE)
        .and_then(|amount| amount.checked_add(jitosol_remainder))
        .ok_or(RouterError::MathOverflow)?;
    let https = cycles
        .checked_mul(HTTPS_UNITS_PER_CYCLE)
        .and_then(|amount| amount.checked_add(https_remainder))
        .ok_or(RouterError::MathOverflow)?;
    let hail = cycles
        .checked_mul(HAIL_UNITS_PER_CYCLE)
        .and_then(|amount| amount.checked_add(hail_remainder))
        .ok_or(RouterError::MathOverflow)?;
    let liquidity_fund = cycles
        .checked_mul(LIQUIDITY_UNITS_PER_CYCLE)
        .ok_or(RouterError::MathOverflow)?;
    Ok(GrossAllocation {
        jitosol,
        https,
        hail,
        liquidity_fund,
    })
}

fn checked_u64(value: u128) -> Result<u64> {
    u64::try_from(value).map_err(|_| error!(RouterError::MathOverflow))
}

fn mul_div_ceil(a: u64, b: u64, denominator: u64) -> Result<u64> {
    require!(denominator > 0, RouterError::DivisionByZero);
    let numerator = (a as u128)
        .checked_mul(b as u128)
        .ok_or(RouterError::MathOverflow)?;
    let denominator = denominator as u128;
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    let result = if remainder == 0 {
        quotient
    } else {
        quotient.checked_add(1).ok_or(RouterError::MathOverflow)?
    };
    checked_u64(result)
}

#[inline(never)]
fn execute_jitosol_leg(
    ctx: &mut Context<RetailMint>,
    input: u64,
    output: u64,
    mode: u8,
) -> Result<(u64, u64)> {
    execute_leg(
        &ctx.accounts.config,
        &ctx.accounts.adapter_program,
        &ctx.accounts.user,
        &mut ctx.accounts.user_usdc,
        &mut ctx.accounts.user_jitosol,
        &ctx.accounts.pool_jitosol_usdc,
        &ctx.accounts.pool_jitosol_output,
        &ctx.accounts.adapter_pool_authority,
        &ctx.accounts.usdc_mint,
        &ctx.accounts.jitosol_mint,
        &ctx.accounts.token_program,
        input,
        output,
        mode,
    )
}

#[inline(never)]
fn execute_https_leg(
    ctx: &mut Context<RetailMint>,
    input: u64,
    output: u64,
    mode: u8,
) -> Result<(u64, u64)> {
    execute_leg(
        &ctx.accounts.config,
        &ctx.accounts.adapter_program,
        &ctx.accounts.user,
        &mut ctx.accounts.user_usdc,
        &mut ctx.accounts.user_https,
        &ctx.accounts.pool_https_usdc,
        &ctx.accounts.pool_https_output,
        &ctx.accounts.adapter_pool_authority,
        &ctx.accounts.usdc_mint,
        &ctx.accounts.https_mint,
        &ctx.accounts.token_program,
        input,
        output,
        mode,
    )
}

#[inline(never)]
fn execute_hail_leg(
    ctx: &mut Context<RetailMint>,
    input: u64,
    output: u64,
    mode: u8,
) -> Result<(u64, u64)> {
    execute_leg(
        &ctx.accounts.config,
        &ctx.accounts.adapter_program,
        &ctx.accounts.user,
        &mut ctx.accounts.user_usdc,
        &mut ctx.accounts.user_hail,
        &ctx.accounts.pool_hail_usdc,
        &ctx.accounts.pool_hail_output,
        &ctx.accounts.adapter_pool_authority,
        &ctx.accounts.usdc_mint,
        &ctx.accounts.hail_mint,
        &ctx.accounts.token_program,
        input,
        output,
        mode,
    )
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn execute_leg<'info>(
    config: &Account<'info, RouterConfig>,
    adapter_program: &UncheckedAccount<'info>,
    user: &Signer<'info>,
    user_usdc: &mut Account<'info, TokenAccount>,
    user_output: &mut Account<'info, TokenAccount>,
    pool_usdc: &UncheckedAccount<'info>,
    pool_output: &UncheckedAccount<'info>,
    pool_authority: &UncheckedAccount<'info>,
    usdc_mint: &Account<'info, Mint>,
    output_mint: &Account<'info, Mint>,
    token_program: &Program<'info, Token>,
    input_amount: u64,
    quoted_output: u64,
    mode: u8,
) -> Result<(u64, u64)> {
    let usdc_before = user_usdc.amount;
    let output_before = user_output.amount;

    // The router performs the only user-authorized transfer itself. The adapter
    // never receives the user signer or the user's USDC account, so even a
    // compromised adapter cannot retain a delegate or alter user account authority.
    transfer_leg_input(
        user,
        user_usdc,
        pool_usdc,
        usdc_mint,
        token_program,
        input_amount,
    )?;

    let mut data = ADAPTER_EXECUTE_SWAP_DISCRIMINATOR.to_vec();
    AdapterInstructionArgs {
        input_amount,
        quoted_output,
        mode,
    }
    .serialize(&mut data)?;
    let instruction = Instruction {
        program_id: adapter_program.key(),
        accounts: vec![
            AccountMeta::new_readonly(config.key(), true),
            AccountMeta::new(user_output.key(), false),
            AccountMeta::new(pool_usdc.key(), false),
            AccountMeta::new(pool_output.key(), false),
            AccountMeta::new_readonly(pool_authority.key(), false),
            AccountMeta::new_readonly(usdc_mint.key(), false),
            AccountMeta::new_readonly(output_mint.key(), false),
            AccountMeta::new_readonly(token_program.key(), false),
        ],
        data,
    };
    let bump_seed = [config.config_bump];
    let signer_seeds: &[&[&[u8]]] = &[&[b"router-config", &bump_seed]];
    invoke_signed(
        &instruction,
        &[
            config.to_account_info(),
            user_output.to_account_info(),
            pool_usdc.to_account_info(),
            pool_output.to_account_info(),
            pool_authority.to_account_info(),
            usdc_mint.to_account_info(),
            output_mint.to_account_info(),
            token_program.to_account_info(),
            adapter_program.to_account_info(),
        ],
        signer_seeds,
    )?;
    user_usdc.reload()?;
    user_output.reload()?;
    let spent = usdc_before
        .checked_sub(user_usdc.amount)
        .ok_or(RouterError::InvalidBalanceDelta)?;
    let received = user_output
        .amount
        .checked_sub(output_before)
        .ok_or(RouterError::InvalidBalanceDelta)?;
    Ok((spent, received))
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn transfer_leg_input<'info>(
    user: &Signer<'info>,
    user_usdc: &Account<'info, TokenAccount>,
    pool_usdc: &UncheckedAccount<'info>,
    usdc_mint: &Account<'info, Mint>,
    token_program: &Program<'info, Token>,
    amount: u64,
) -> Result<()> {
    let accounts = TransferChecked {
        from: user_usdc.to_account_info(),
        mint: usdc_mint.to_account_info(),
        to: pool_usdc.to_account_info(),
        authority: user.to_account_info(),
    };
    token::transfer_checked(
        CpiContext::new(token_program.key(), accounts),
        amount,
        usdc_mint.decimals,
    )
}

#[inline(never)]
fn validate_leg(
    spent: u64,
    received: u64,
    budget: u64,
    max_input: u64,
    min_output: u64,
) -> Result<()> {
    require!(spent == budget, RouterError::UnexpectedLegSpend);
    require!(spent <= max_input, RouterError::LegInputExceeded);
    require!(received >= min_output, RouterError::LegOutputBelowMinimum);
    Ok(())
}

#[inline(never)]
fn transfer_reserve(ctx: &Context<RetailMint>, amount: u64) -> Result<()> {
    let accounts = TransferChecked {
        from: ctx.accounts.user_usdc.to_account_info(),
        mint: ctx.accounts.usdc_mint.to_account_info(),
        to: ctx.accounts.reserve_usdc.to_account_info(),
        authority: ctx.accounts.user.to_account_info(),
    };
    token::transfer_checked(
        CpiContext::new(ctx.accounts.token_program.key(), accounts),
        amount,
        ctx.accounts.usdc_mint.decimals,
    )
}

#[inline(never)]
fn validate_retail_bindings(ctx: &Context<RetailMint>) -> Result<()> {
    let config = &ctx.accounts.config;
    let bindings = [
        (config.usdc_mint, ctx.accounts.usdc_mint.key()),
        (config.reserve_usdc, ctx.accounts.reserve_usdc.key()),
        (
            config.index_core_program,
            ctx.accounts.index_core_program.key(),
        ),
        (config.v1_config, ctx.accounts.v1_config.key()),
        (config.index_mint, ctx.accounts.index_mint.key()),
        (config.jitosol_mint, ctx.accounts.jitosol_mint.key()),
        (config.https_mint, ctx.accounts.https_mint.key()),
        (config.hail_mint, ctx.accounts.hail_mint.key()),
        (config.vault_jitosol, ctx.accounts.vault_jitosol.key()),
        (config.vault_https, ctx.accounts.vault_https.key()),
        (config.vault_hail, ctx.accounts.vault_hail.key()),
        (config.adapter_program, ctx.accounts.adapter_program.key()),
        (
            config.adapter_pool_authority,
            ctx.accounts.adapter_pool_authority.key(),
        ),
        (
            config.pool_jitosol_usdc,
            ctx.accounts.pool_jitosol_usdc.key(),
        ),
        (
            config.pool_jitosol_output,
            ctx.accounts.pool_jitosol_output.key(),
        ),
        (config.pool_https_usdc, ctx.accounts.pool_https_usdc.key()),
        (
            config.pool_https_output,
            ctx.accounts.pool_https_output.key(),
        ),
        (config.pool_hail_usdc, ctx.accounts.pool_hail_usdc.key()),
        (config.pool_hail_output, ctx.accounts.pool_hail_output.key()),
    ];
    for (expected, actual) in bindings {
        require_keys_eq!(expected, actual, RouterError::InvalidRouterBinding);
    }
    Ok(())
}

fn validate_v1_bindings(ctx: &Context<InitializeRouter>) -> Result<()> {
    let program = ctx.accounts.index_core_program.key();
    let (expected_config, _) = Pubkey::find_program_address(&[b"config"], &program);
    let (expected_index_mint, _) = Pubkey::find_program_address(&[b"index-mint"], &program);
    let config_key = ctx.accounts.v1_config.key();

    // The singleton router cannot be captured by a first caller after deployment.
    // Only the already-bound V1 administrator may select the USDC mint and adapter.
    require_keys_eq!(
        ctx.accounts.admin.key(),
        ctx.accounts.v1_config.admin,
        RouterError::UnauthorizedInitializer
    );
    let (expected_jitosol_vault, _) =
        Pubkey::find_program_address(&[b"vault-jitosol", config_key.as_ref()], &program);
    let (expected_https_vault, _) =
        Pubkey::find_program_address(&[b"vault-https", config_key.as_ref()], &program);
    let (expected_hail_vault, _) =
        Pubkey::find_program_address(&[b"vault-hail", config_key.as_ref()], &program);

    require_keys_eq!(config_key, expected_config, RouterError::InvalidV1Binding);
    require_keys_eq!(
        ctx.accounts.index_mint.key(),
        expected_index_mint,
        RouterError::InvalidV1Binding
    );
    require_keys_eq!(
        ctx.accounts.v1_config.index_mint,
        ctx.accounts.index_mint.key(),
        RouterError::InvalidV1Binding
    );
    require_keys_eq!(
        ctx.accounts.v1_config.jitosol_mint,
        ctx.accounts.jitosol_mint.key(),
        RouterError::InvalidV1Binding
    );
    require_keys_eq!(
        ctx.accounts.v1_config.https_mint,
        ctx.accounts.https_mint.key(),
        RouterError::InvalidV1Binding
    );
    require_keys_eq!(
        ctx.accounts.v1_config.hail_mint,
        ctx.accounts.hail_mint.key(),
        RouterError::InvalidV1Binding
    );
    require_keys_eq!(
        ctx.accounts.vault_jitosol.key(),
        expected_jitosol_vault,
        RouterError::InvalidV1Binding
    );
    require_keys_eq!(
        ctx.accounts.vault_https.key(),
        expected_https_vault,
        RouterError::InvalidV1Binding
    );
    require_keys_eq!(
        ctx.accounts.vault_hail.key(),
        expected_hail_vault,
        RouterError::InvalidV1Binding
    );
    Ok(())
}

fn validate_adapter_bindings(ctx: &Context<InitializeRouter>) -> Result<()> {
    let (expected_authority, _) =
        Pubkey::find_program_address(&[b"pool-authority"], &ctx.accounts.adapter_program.key());
    require_keys_eq!(
        ctx.accounts.adapter_pool_authority.key(),
        expected_authority,
        RouterError::InvalidAdapterAuthority
    );
    let keys = [
        ctx.accounts.pool_jitosol_usdc.key(),
        ctx.accounts.pool_jitosol_output.key(),
        ctx.accounts.pool_https_usdc.key(),
        ctx.accounts.pool_https_output.key(),
        ctx.accounts.pool_hail_usdc.key(),
        ctx.accounts.pool_hail_output.key(),
    ];
    for i in 0..keys.len() {
        for j in (i + 1)..keys.len() {
            require_keys_neq!(keys[i], keys[j], RouterError::AliasedAccount);
        }
    }
    Ok(())
}

#[event]
pub struct RouterInitialized {
    pub admin: Pubkey,
    pub usdc_mint: Pubkey,
    pub v1_config: Pubkey,
    pub adapter_program: Pubkey,
    pub reserve_usdc: Pubkey,
}

#[event]
pub struct RetailPauseChanged {
    pub paused: bool,
}

#[event]
pub struct LiquidityEligibilityChanged {
    pub accounted_undeployed_usdc: u64,
    pub eligible_batches: u64,
    pub remainder_usdc: u64,
}

#[event]
pub struct RetailMintCompleted {
    pub user: Pubkey,
    pub gross_usdc: u64,
    pub jitosol_usdc_spent: u64,
    pub https_usdc_spent: u64,
    pub hail_usdc_spent: u64,
    pub liquidity_fund_contribution: u64,
    pub jitosol_acquired: u64,
    pub https_acquired: u64,
    pub hail_acquired: u64,
    pub jitosol_deposited: u64,
    pub https_deposited: u64,
    pub hail_deposited: u64,
    pub index_received: u64,
    pub accounted_undeployed_usdc: u64,
    pub eligible_batches: u64,
}

#[error_code]
pub enum RouterError {
    #[msg("Amount must be greater than zero")]
    ZeroAmount,
    #[msg("Minimum outputs must be greater than zero")]
    ZeroMinimumOutput,
    #[msg("Gross input is too small for all four nonzero allocations")]
    AmountTooSmall,
    #[msg("Retail minting is paused")]
    RetailMintPaused,
    #[msg("Quote deadline has expired")]
    ExpiredDeadline,
    #[msg("USDC mint must use six decimals")]
    InvalidUsdcDecimals,
    #[msg("Only the V1 administrator may initialize the retail router")]
    UnauthorizedInitializer,
    #[msg("V1 account binding is invalid")]
    InvalidV1Binding,
    #[msg("Retail account does not match the immutable router configuration")]
    InvalidRouterBinding,
    #[msg("Adapter pool authority is invalid")]
    InvalidAdapterAuthority,
    #[msg("Mutable accounts must not alias")]
    AliasedAccount,
    #[msg("Per-leg USDC input exceeds the user's maximum")]
    LegInputExceeded,
    #[msg("Adapter spent a different amount than the deterministic leg budget")]
    UnexpectedLegSpend,
    #[msg("Per-leg constituent output is below the user's minimum")]
    LegOutputBelowMinimum,
    #[msg("Freshly acquired backing is below V1's current requirement")]
    InsufficientFreshBacking,
    #[msg("Final INDEX output is below the user's minimum")]
    FinalIndexSlippage,
    #[msg("INDEX balance delta differs from the V1 request")]
    UnexpectedIndexDelta,
    #[msg("Invalid token balance delta")]
    InvalidBalanceDelta,
    #[msg("V1 INDEX supply is zero")]
    ZeroV1Supply,
    #[msg("A V1 constituent requirement rounded to zero")]
    V1RequirementRoundsToZero,
    #[msg("Arithmetic overflow")]
    MathOverflow,
    #[msg("Division by zero")]
    DivisionByZero,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_conserved(gross: u64) {
        let allocation = allocate_gross(gross).unwrap();
        let total = allocation
            .jitosol
            .checked_add(allocation.https)
            .unwrap()
            .checked_add(allocation.hail)
            .unwrap()
            .checked_add(allocation.liquidity_fund)
            .unwrap();
        assert_eq!(total, gross);
    }

    #[test]
    fn exact_allocation_vector() {
        assert_eq!(
            allocate_gross(100).unwrap(),
            GrossAllocation {
                jitosol: 50,
                https: 25,
                hail: 20,
                liquidity_fund: 5,
            }
        );
    }

    #[test]
    fn remainder_is_assigned_to_jitosol() {
        assert_eq!(
            allocate_gross(101).unwrap(),
            GrossAllocation {
                jitosol: 51,
                https: 25,
                hail: 20,
                liquidity_fund: 5,
            }
        );
        assert_eq!(
            allocate_gross(20).unwrap(),
            GrossAllocation {
                jitosol: 10,
                https: 5,
                hail: 4,
                liquidity_fund: 1,
            }
        );
    }

    #[test]
    fn allocation_conserves_and_is_monotonic() {
        let mut previous = allocate_gross(1).unwrap();
        for gross in 1..=100_000_u64 {
            let current = allocate_gross(gross).unwrap();
            assert_conserved(gross);
            assert!(current.jitosol >= previous.jitosol);
            assert!(current.https >= previous.https);
            assert!(current.hail >= previous.hail);
            assert!(current.liquidity_fund >= previous.liquidity_fund);
            previous = current;
        }
    }

    #[test]
    fn allocation_handles_fixed_threshold_and_limit_vectors() {
        for gross in [
            1_u64,
            19,
            20,
            21,
            24_999_999,
            25_000_000,
            25_000_001,
            500_000_000,
            u64::MAX,
        ] {
            assert_conserved(gross);
        }
    }

    #[test]
    fn threshold_accounting_is_exact() {
        for accounted in [0_u64, 24_999_999, 25_000_000, 25_000_001, 75_000_123] {
            let batches = accounted / LIQUIDITY_THRESHOLD;
            let remainder = accounted % LIQUIDITY_THRESHOLD;
            assert_eq!(batches * LIQUIDITY_THRESHOLD + remainder, accounted);
        }
    }

    #[test]
    fn v1_ceil_requirement_is_never_below_exact_fraction() {
        for request in 1_u64..=128 {
            for balance in 1_u64..=128 {
                for supply in 1_u64..=64 {
                    let required = mul_div_ceil(request, balance, supply).unwrap() as u128;
                    assert!(required * supply as u128 >= request as u128 * balance as u128);
                }
            }
        }
    }

    #[test]
    fn near_limit_v1_math_is_checked() {
        assert_eq!(
            mul_div_ceil(u64::MAX, u64::MAX, u64::MAX).unwrap(),
            u64::MAX
        );
        assert!(mul_div_ceil(u64::MAX, u64::MAX, 1).is_err());
    }
}
