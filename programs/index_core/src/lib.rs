use anchor_lang::prelude::*;
use anchor_spl::token::{self, Burn, Mint, MintTo, Token, TokenAccount, TransferChecked};

declare_id!("8mSjV5x4ExpnCSckLs7JbmkDgenApH8Z6NE6KfotkrFk");

const INDEX_DECIMALS: u8 = 6;
const JITOSOL_WEIGHT_PARTS: u16 = 50;
const HTTPS_WEIGHT_PARTS: u16 = 25;
const HAIL_WEIGHT_PARTS: u16 = 20;
const BACKING_PARTS_TOTAL: u16 = 95;
const RETAIL_LIQUIDITY_BPS: u16 = 500; // 5%
const LP_BATCH_USDC_BASE_UNITS: u64 = 25_000_000; // 25 USDC, assuming 6 decimals in the router

#[program]
pub mod index_core {
    use super::*;

    /// Initializes the immutable constituent set, the INDEX mint, and three PDA vaults.
    /// The INDEX mint is its own PDA mint authority; no external wallet receives mint authority.
    pub fn initialize_index(ctx: Context<InitializeIndex>) -> Result<()> {
        let config = &mut ctx.accounts.config;
        config.admin = ctx.accounts.admin.key();
        config.index_mint = ctx.accounts.index_mint.key();
        config.jitosol_mint = ctx.accounts.jitosol_mint.key();
        config.https_mint = ctx.accounts.https_mint.key();
        config.hail_mint = ctx.accounts.hail_mint.key();
        config.genesis_finalized = false;
        config.mint_paused = false;
        config.jitosol_weight_parts = JITOSOL_WEIGHT_PARTS;
        config.https_weight_parts = HTTPS_WEIGHT_PARTS;
        config.hail_weight_parts = HAIL_WEIGHT_PARTS;
        config.backing_parts_total = BACKING_PARTS_TOTAL;
        config.retail_liquidity_bps = RETAIL_LIQUIDITY_BPS;
        config.lp_batch_usdc_base_units = LP_BATCH_USDC_BASE_UNITS;
        config.config_bump = ctx.bumps.config;
        config.index_mint_bump = ctx.bumps.index_mint;
        config.vault_jitosol_bump = ctx.bumps.vault_jitosol;
        config.vault_https_bump = ctx.bumps.vault_https;
        config.vault_hail_bump = ctx.bumps.vault_hail;
        Ok(())
    }

    /// One-time founder-funded genesis.
    /// All backing is transferred first, then the initial INDEX supply is minted atomically.
    pub fn genesis_deposit(
        ctx: Context<GenesisDeposit>,
        jitosol_amount: u64,
        https_amount: u64,
        hail_amount: u64,
        initial_index_supply: u64,
    ) -> Result<()> {
        require!(
            !ctx.accounts.config.genesis_finalized,
            IndexError::GenesisAlreadyFinalized
        );
        require!(!ctx.accounts.config.mint_paused, IndexError::MintPaused);
        require!(
            ctx.accounts.index_mint.supply == 0,
            IndexError::GenesisSupplyAlreadyExists
        );
        require!(jitosol_amount > 0, IndexError::ZeroAmount);
        require!(https_amount > 0, IndexError::ZeroAmount);
        require!(hail_amount > 0, IndexError::ZeroAmount);
        require!(initial_index_supply > 0, IndexError::ZeroAmount);

        transfer_in(
            &ctx.accounts.token_program,
            &ctx.accounts.admin,
            &ctx.accounts.admin_jitosol,
            &ctx.accounts.jitosol_mint,
            &ctx.accounts.vault_jitosol,
            jitosol_amount,
        )?;
        transfer_in(
            &ctx.accounts.token_program,
            &ctx.accounts.admin,
            &ctx.accounts.admin_https,
            &ctx.accounts.https_mint,
            &ctx.accounts.vault_https,
            https_amount,
        )?;
        transfer_in(
            &ctx.accounts.token_program,
            &ctx.accounts.admin,
            &ctx.accounts.admin_hail,
            &ctx.accounts.hail_mint,
            &ctx.accounts.vault_hail,
            hail_amount,
        )?;

        mint_index(
            &ctx.accounts.token_program,
            &ctx.accounts.index_mint,
            &ctx.accounts.admin_index,
            ctx.accounts.config.index_mint_bump,
            initial_index_supply,
        )?;

        emit!(GenesisDeposited {
            jitosol_amount,
            https_amount,
            hail_amount,
            index_minted: initial_index_supply,
        });
        Ok(())
    }

    /// Irreversibly closes the special genesis path.
    pub fn finalize_genesis(ctx: Context<AdminConfig>) -> Result<()> {
        require!(
            !ctx.accounts.config.genesis_finalized,
            IndexError::GenesisAlreadyFinalized
        );
        require!(
            ctx.accounts.index_mint.supply > 0,
            IndexError::GenesisNotFunded
        );
        ctx.accounts.config.genesis_finalized = true;
        emit!(GenesisFinalized {
            supply: ctx.accounts.index_mint.supply
        });
        Ok(())
    }

    /// Mints new INDEX only after depositing the current pro-rata quantities already
    /// represented by the vault. No market price or oracle is required for solvency.
    pub fn mint_in_kind(ctx: Context<MintInKind>, requested_index_amount: u64) -> Result<()> {
        require!(
            ctx.accounts.config.genesis_finalized,
            IndexError::GenesisNotFinalized
        );
        require!(!ctx.accounts.config.mint_paused, IndexError::MintPaused);
        require!(requested_index_amount > 0, IndexError::ZeroAmount);

        let supply = ctx.accounts.index_mint.supply;
        require!(supply > 0, IndexError::ZeroSupply);

        let required_jitosol = mul_div_ceil(
            requested_index_amount,
            ctx.accounts.vault_jitosol.amount,
            supply,
        )?;
        let required_https = mul_div_ceil(
            requested_index_amount,
            ctx.accounts.vault_https.amount,
            supply,
        )?;
        let required_hail = mul_div_ceil(
            requested_index_amount,
            ctx.accounts.vault_hail.amount,
            supply,
        )?;

        require!(required_jitosol > 0, IndexError::DepositRoundsToZero);
        require!(required_https > 0, IndexError::DepositRoundsToZero);
        require!(required_hail > 0, IndexError::DepositRoundsToZero);

        transfer_in(
            &ctx.accounts.token_program,
            &ctx.accounts.user,
            &ctx.accounts.user_jitosol,
            &ctx.accounts.jitosol_mint,
            &ctx.accounts.vault_jitosol,
            required_jitosol,
        )?;
        transfer_in(
            &ctx.accounts.token_program,
            &ctx.accounts.user,
            &ctx.accounts.user_https,
            &ctx.accounts.https_mint,
            &ctx.accounts.vault_https,
            required_https,
        )?;
        transfer_in(
            &ctx.accounts.token_program,
            &ctx.accounts.user,
            &ctx.accounts.user_hail,
            &ctx.accounts.hail_mint,
            &ctx.accounts.vault_hail,
            required_hail,
        )?;

        mint_index(
            &ctx.accounts.token_program,
            &ctx.accounts.index_mint,
            &ctx.accounts.user_index,
            ctx.accounts.config.index_mint_bump,
            requested_index_amount,
        )?;

        emit!(IndexMinted {
            owner: ctx.accounts.user.key(),
            index_amount: requested_index_amount,
            jitosol_amount: required_jitosol,
            https_amount: required_https,
            hail_amount: required_hail,
        });
        Ok(())
    }

    /// Burns INDEX and releases the same fraction of every backing vault.
    /// Redemption intentionally remains available even when minting is paused.
    pub fn redeem_in_kind(ctx: Context<RedeemInKind>, index_amount: u64) -> Result<()> {
        require!(
            ctx.accounts.config.genesis_finalized,
            IndexError::GenesisNotFinalized
        );
        require!(index_amount > 0, IndexError::ZeroAmount);

        let supply = ctx.accounts.index_mint.supply;
        require!(supply > 0, IndexError::ZeroSupply);
        require!(index_amount <= supply, IndexError::AmountExceedsSupply);

        let jitosol_out = mul_div_floor(index_amount, ctx.accounts.vault_jitosol.amount, supply)?;
        let https_out = mul_div_floor(index_amount, ctx.accounts.vault_https.amount, supply)?;
        let hail_out = mul_div_floor(index_amount, ctx.accounts.vault_hail.amount, supply)?;

        require!(jitosol_out > 0, IndexError::RedemptionRoundsToZero);
        require!(https_out > 0, IndexError::RedemptionRoundsToZero);
        require!(hail_out > 0, IndexError::RedemptionRoundsToZero);

        let burn_accounts = Burn {
            mint: ctx.accounts.index_mint.to_account_info(),
            from: ctx.accounts.user_index.to_account_info(),
            authority: ctx.accounts.user.to_account_info(),
        };
        let burn_ctx = CpiContext::new(ctx.accounts.token_program.key(), burn_accounts);
        token::burn(burn_ctx, index_amount)?;

        transfer_out(
            &ctx.accounts.token_program,
            &ctx.accounts.vault_jitosol,
            &ctx.accounts.jitosol_mint,
            &ctx.accounts.user_jitosol,
            b"vault-jitosol",
            ctx.accounts.config.key(),
            ctx.accounts.config.vault_jitosol_bump,
            jitosol_out,
        )?;
        transfer_out(
            &ctx.accounts.token_program,
            &ctx.accounts.vault_https,
            &ctx.accounts.https_mint,
            &ctx.accounts.user_https,
            b"vault-https",
            ctx.accounts.config.key(),
            ctx.accounts.config.vault_https_bump,
            https_out,
        )?;
        transfer_out(
            &ctx.accounts.token_program,
            &ctx.accounts.vault_hail,
            &ctx.accounts.hail_mint,
            &ctx.accounts.user_hail,
            b"vault-hail",
            ctx.accounts.config.key(),
            ctx.accounts.config.vault_hail_bump,
            hail_out,
        )?;

        emit!(IndexRedeemed {
            owner: ctx.accounts.user.key(),
            index_burned: index_amount,
            jitosol_amount: jitosol_out,
            https_amount: https_out,
            hail_amount: hail_out,
        });
        Ok(())
    }

    pub fn set_mint_paused(ctx: Context<AdminConfig>, paused: bool) -> Result<()> {
        ctx.accounts.config.mint_paused = paused;
        emit!(MintPauseChanged { paused });
        Ok(())
    }
}

#[derive(Accounts)]
pub struct InitializeIndex<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,

    #[account(
        init,
        payer = admin,
        space = 8 + IndexConfig::INIT_SPACE,
        seeds = [b"config"],
        bump
    )]
    pub config: Box<Account<'info, IndexConfig>>,

    #[account(
        init,
        payer = admin,
        mint::decimals = INDEX_DECIMALS,
        mint::authority = index_mint,
        seeds = [b"index-mint"],
        bump
    )]
    pub index_mint: Account<'info, Mint>,

    #[account(
        constraint = jitosol_mint.key() != https_mint.key() @ IndexError::DuplicateConstituentMint,
        constraint = jitosol_mint.key() != hail_mint.key() @ IndexError::DuplicateConstituentMint,
    )]
    pub jitosol_mint: Account<'info, Mint>,
    #[account(
        constraint = https_mint.key() != hail_mint.key() @ IndexError::DuplicateConstituentMint,
    )]
    pub https_mint: Account<'info, Mint>,
    pub hail_mint: Account<'info, Mint>,

    #[account(
        init,
        payer = admin,
        token::mint = jitosol_mint,
        token::authority = vault_jitosol,
        seeds = [b"vault-jitosol", config.key().as_ref()],
        bump
    )]
    pub vault_jitosol: Account<'info, TokenAccount>,

    #[account(
        init,
        payer = admin,
        token::mint = https_mint,
        token::authority = vault_https,
        seeds = [b"vault-https", config.key().as_ref()],
        bump
    )]
    pub vault_https: Account<'info, TokenAccount>,

    #[account(
        init,
        payer = admin,
        token::mint = hail_mint,
        token::authority = vault_hail,
        seeds = [b"vault-hail", config.key().as_ref()],
        bump
    )]
    pub vault_hail: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
    pub rent: Sysvar<'info, Rent>,
}

#[derive(Accounts)]
pub struct GenesisDeposit<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,

    #[account(
        seeds = [b"config"],
        bump = config.config_bump,
        has_one = admin,
        has_one = index_mint,
        has_one = jitosol_mint,
        has_one = https_mint,
        has_one = hail_mint,
    )]
    pub config: Box<Account<'info, IndexConfig>>,

    #[account(mut, seeds = [b"index-mint"], bump = config.index_mint_bump)]
    pub index_mint: Box<Account<'info, Mint>>,

    pub jitosol_mint: Box<Account<'info, Mint>>,
    pub https_mint: Box<Account<'info, Mint>>,
    pub hail_mint: Box<Account<'info, Mint>>,

    #[account(mut, token::mint = jitosol_mint, token::authority = admin)]
    pub admin_jitosol: Box<Account<'info, TokenAccount>>,
    #[account(mut, token::mint = https_mint, token::authority = admin)]
    pub admin_https: Box<Account<'info, TokenAccount>>,
    #[account(mut, token::mint = hail_mint, token::authority = admin)]
    pub admin_hail: Box<Account<'info, TokenAccount>>,
    #[account(mut, token::mint = index_mint, token::authority = admin)]
    pub admin_index: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        seeds = [b"vault-jitosol", config.key().as_ref()],
        bump = config.vault_jitosol_bump,
        token::mint = jitosol_mint,
        token::authority = vault_jitosol,
    )]
    pub vault_jitosol: Box<Account<'info, TokenAccount>>,
    #[account(
        mut,
        seeds = [b"vault-https", config.key().as_ref()],
        bump = config.vault_https_bump,
        token::mint = https_mint,
        token::authority = vault_https,
    )]
    pub vault_https: Box<Account<'info, TokenAccount>>,
    #[account(
        mut,
        seeds = [b"vault-hail", config.key().as_ref()],
        bump = config.vault_hail_bump,
        token::mint = hail_mint,
        token::authority = vault_hail,
    )]
    pub vault_hail: Box<Account<'info, TokenAccount>>,

    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct AdminConfig<'info> {
    pub admin: Signer<'info>,
    #[account(
        mut,
        seeds = [b"config"],
        bump = config.config_bump,
        has_one = admin,
        has_one = index_mint,
    )]
    pub config: Account<'info, IndexConfig>,
    #[account(seeds = [b"index-mint"], bump = config.index_mint_bump)]
    pub index_mint: Account<'info, Mint>,
}

#[derive(Accounts)]
pub struct MintInKind<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    #[account(
        seeds = [b"config"],
        bump = config.config_bump,
        has_one = index_mint,
        has_one = jitosol_mint,
        has_one = https_mint,
        has_one = hail_mint,
    )]
    pub config: Box<Account<'info, IndexConfig>>,

    #[account(mut, seeds = [b"index-mint"], bump = config.index_mint_bump)]
    pub index_mint: Box<Account<'info, Mint>>,
    pub jitosol_mint: Box<Account<'info, Mint>>,
    pub https_mint: Box<Account<'info, Mint>>,
    pub hail_mint: Box<Account<'info, Mint>>,

    #[account(mut, token::mint = jitosol_mint, token::authority = user)]
    pub user_jitosol: Box<Account<'info, TokenAccount>>,
    #[account(mut, token::mint = https_mint, token::authority = user)]
    pub user_https: Box<Account<'info, TokenAccount>>,
    #[account(mut, token::mint = hail_mint, token::authority = user)]
    pub user_hail: Box<Account<'info, TokenAccount>>,
    #[account(mut, token::mint = index_mint, token::authority = user)]
    pub user_index: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        seeds = [b"vault-jitosol", config.key().as_ref()],
        bump = config.vault_jitosol_bump,
        token::mint = jitosol_mint,
        token::authority = vault_jitosol,
    )]
    pub vault_jitosol: Box<Account<'info, TokenAccount>>,
    #[account(
        mut,
        seeds = [b"vault-https", config.key().as_ref()],
        bump = config.vault_https_bump,
        token::mint = https_mint,
        token::authority = vault_https,
    )]
    pub vault_https: Box<Account<'info, TokenAccount>>,
    #[account(
        mut,
        seeds = [b"vault-hail", config.key().as_ref()],
        bump = config.vault_hail_bump,
        token::mint = hail_mint,
        token::authority = vault_hail,
    )]
    pub vault_hail: Box<Account<'info, TokenAccount>>,

    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct RedeemInKind<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    #[account(
        seeds = [b"config"],
        bump = config.config_bump,
        has_one = index_mint,
        has_one = jitosol_mint,
        has_one = https_mint,
        has_one = hail_mint,
    )]
    pub config: Box<Account<'info, IndexConfig>>,

    #[account(mut, seeds = [b"index-mint"], bump = config.index_mint_bump)]
    pub index_mint: Box<Account<'info, Mint>>,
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

    #[account(
        mut,
        seeds = [b"vault-jitosol", config.key().as_ref()],
        bump = config.vault_jitosol_bump,
        token::mint = jitosol_mint,
        token::authority = vault_jitosol,
    )]
    pub vault_jitosol: Box<Account<'info, TokenAccount>>,
    #[account(
        mut,
        seeds = [b"vault-https", config.key().as_ref()],
        bump = config.vault_https_bump,
        token::mint = https_mint,
        token::authority = vault_https,
    )]
    pub vault_https: Box<Account<'info, TokenAccount>>,
    #[account(
        mut,
        seeds = [b"vault-hail", config.key().as_ref()],
        bump = config.vault_hail_bump,
        token::mint = hail_mint,
        token::authority = vault_hail,
    )]
    pub vault_hail: Box<Account<'info, TokenAccount>>,

    pub token_program: Program<'info, Token>,
}

#[account]
#[derive(InitSpace)]
pub struct IndexConfig {
    pub admin: Pubkey,
    pub index_mint: Pubkey,
    pub jitosol_mint: Pubkey,
    pub https_mint: Pubkey,
    pub hail_mint: Pubkey,
    pub genesis_finalized: bool,
    pub mint_paused: bool,
    pub jitosol_weight_parts: u16,
    pub https_weight_parts: u16,
    pub hail_weight_parts: u16,
    pub backing_parts_total: u16,
    pub retail_liquidity_bps: u16,
    pub lp_batch_usdc_base_units: u64,
    pub config_bump: u8,
    pub index_mint_bump: u8,
    pub vault_jitosol_bump: u8,
    pub vault_https_bump: u8,
    pub vault_hail_bump: u8,
}

#[event]
pub struct GenesisDeposited {
    pub jitosol_amount: u64,
    pub https_amount: u64,
    pub hail_amount: u64,
    pub index_minted: u64,
}

#[event]
pub struct GenesisFinalized {
    pub supply: u64,
}

#[event]
pub struct IndexMinted {
    pub owner: Pubkey,
    pub index_amount: u64,
    pub jitosol_amount: u64,
    pub https_amount: u64,
    pub hail_amount: u64,
}

#[event]
pub struct IndexRedeemed {
    pub owner: Pubkey,
    pub index_burned: u64,
    pub jitosol_amount: u64,
    pub https_amount: u64,
    pub hail_amount: u64,
}

#[event]
pub struct MintPauseChanged {
    pub paused: bool,
}

fn transfer_in<'info>(
    token_program: &Program<'info, Token>,
    authority: &Signer<'info>,
    source: &Account<'info, TokenAccount>,
    mint: &Account<'info, Mint>,
    destination: &Account<'info, TokenAccount>,
    amount: u64,
) -> Result<()> {
    let accounts = TransferChecked {
        from: source.to_account_info(),
        mint: mint.to_account_info(),
        to: destination.to_account_info(),
        authority: authority.to_account_info(),
    };
    let cpi_ctx = CpiContext::new(token_program.key(), accounts);
    token::transfer_checked(cpi_ctx, amount, mint.decimals)
}

fn mint_index<'info>(
    token_program: &Program<'info, Token>,
    index_mint: &Account<'info, Mint>,
    destination: &Account<'info, TokenAccount>,
    mint_bump: u8,
    amount: u64,
) -> Result<()> {
    let bump = [mint_bump];
    let signer_seeds: &[&[&[u8]]] = &[&[b"index-mint", &bump]];
    let accounts = MintTo {
        mint: index_mint.to_account_info(),
        to: destination.to_account_info(),
        authority: index_mint.to_account_info(),
    };
    let cpi_ctx = CpiContext::new(token_program.key(), accounts).with_signer(signer_seeds);
    token::mint_to(cpi_ctx, amount)
}

#[allow(clippy::too_many_arguments)]
fn transfer_out<'info>(
    token_program: &Program<'info, Token>,
    source_vault: &Account<'info, TokenAccount>,
    mint: &Account<'info, Mint>,
    destination: &Account<'info, TokenAccount>,
    vault_seed: &'static [u8],
    config_key: Pubkey,
    vault_bump: u8,
    amount: u64,
) -> Result<()> {
    let bump = [vault_bump];
    let signer_seeds: &[&[&[u8]]] = &[&[vault_seed, config_key.as_ref(), &bump]];
    let accounts = TransferChecked {
        from: source_vault.to_account_info(),
        mint: mint.to_account_info(),
        to: destination.to_account_info(),
        authority: source_vault.to_account_info(),
    };
    let cpi_ctx = CpiContext::new(token_program.key(), accounts).with_signer(signer_seeds);
    token::transfer_checked(cpi_ctx, amount, mint.decimals)
}

fn mul_div_floor(a: u64, b: u64, denominator: u64) -> Result<u64> {
    require!(denominator > 0, IndexError::DivisionByZero);
    let numerator = (a as u128)
        .checked_mul(b as u128)
        .ok_or(IndexError::MathOverflow)?;
    let result = numerator / denominator as u128;
    u64::try_from(result).map_err(|_| error!(IndexError::MathOverflow))
}

fn mul_div_ceil(a: u64, b: u64, denominator: u64) -> Result<u64> {
    require!(denominator > 0, IndexError::DivisionByZero);
    let numerator = (a as u128)
        .checked_mul(b as u128)
        .ok_or(IndexError::MathOverflow)?;
    let denominator = denominator as u128;
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    let result = if remainder == 0 {
        quotient
    } else {
        quotient.checked_add(1).ok_or(IndexError::MathOverflow)?
    };
    u64::try_from(result).map_err(|_| error!(IndexError::MathOverflow))
}

#[error_code]
pub enum IndexError {
    #[msg("Genesis has already been finalized")]
    GenesisAlreadyFinalized,
    #[msg("Genesis has not been finalized")]
    GenesisNotFinalized,
    #[msg("Genesis must be funded before finalization")]
    GenesisNotFunded,
    #[msg("The INDEX mint already has supply; genesis can only run once")]
    GenesisSupplyAlreadyExists,
    #[msg("New minting is paused")]
    MintPaused,
    #[msg("Amount must be greater than zero")]
    ZeroAmount,
    #[msg("INDEX supply is zero")]
    ZeroSupply,
    #[msg("Requested amount exceeds total INDEX supply")]
    AmountExceedsSupply,
    #[msg("Required deposit rounded to zero; request a larger mint amount")]
    DepositRoundsToZero,
    #[msg("Redemption output rounded to zero; redeem a larger INDEX amount")]
    RedemptionRoundsToZero,
    #[msg("Arithmetic overflow")]
    MathOverflow,
    #[msg("Division by zero")]
    DivisionByZero,
    #[msg("Constituent mint accounts must be distinct")]
    DuplicateConstituentMint,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proportional_math_uses_ceil_for_mint() {
        assert_eq!(mul_div_ceil(100, 10, 1_000).unwrap(), 1);
        assert_eq!(mul_div_ceil(101, 10, 1_000).unwrap(), 2);
    }

    #[test]
    fn proportional_math_uses_floor_for_redeem() {
        assert_eq!(mul_div_floor(100, 10, 1_000).unwrap(), 1);
        assert_eq!(mul_div_floor(199, 10, 1_000).unwrap(), 1);
    }

    #[test]
    fn full_redemption_returns_full_vault() {
        assert_eq!(
            mul_div_floor(1_000_000, 987_654_321, 1_000_000).unwrap(),
            987_654_321
        );
    }

    #[test]
    fn near_limit_math_is_checked_without_wrapping() {
        assert_eq!(
            mul_div_floor(u64::MAX, u64::MAX, u64::MAX).unwrap(),
            u64::MAX
        );
        assert_eq!(
            mul_div_ceil(u64::MAX, u64::MAX, u64::MAX).unwrap(),
            u64::MAX
        );
        assert!(mul_div_floor(u64::MAX, u64::MAX, 1).is_err());
        assert!(mul_div_ceil(u64::MAX, u64::MAX, 1).is_err());
        assert!(mul_div_floor(1, 1, 0).is_err());
        assert!(mul_div_ceil(1, 1, 0).is_err());
    }

    #[test]
    fn rounding_properties_hold_across_many_inputs() {
        for a in 1_u64..=128 {
            for b in 1_u64..=128 {
                for denominator in 1_u64..=64 {
                    let floor = mul_div_floor(a, b, denominator).unwrap() as u128;
                    let ceil = mul_div_ceil(a, b, denominator).unwrap() as u128;
                    let numerator = (a as u128) * (b as u128);
                    let denominator = denominator as u128;

                    assert!(floor * denominator <= numerator);
                    assert!(ceil * denominator >= numerator);
                    assert!(ceil - floor <= 1);
                }
            }
        }
    }

    #[test]
    fn mint_rounding_never_dilutes_existing_claim() {
        for supply in 1_u64..=64 {
            for vault_balance in 1_u64..=64 {
                for requested in 1_u64..=64 {
                    let required = mul_div_ceil(requested, vault_balance, supply).unwrap();
                    let post_balance = vault_balance as u128 + required as u128;
                    let post_supply = supply as u128 + requested as u128;
                    assert!(post_balance * supply as u128 >= vault_balance as u128 * post_supply);
                }
            }
        }
    }

    #[test]
    fn mint_then_redeem_residue_never_favors_minter() {
        for supply in 1_u64..=64 {
            for vault_balance in 1_u64..=64 {
                for requested in 1_u64..=64 {
                    let required = mul_div_ceil(requested, vault_balance, supply).unwrap();
                    let post_balance = vault_balance.checked_add(required).unwrap();
                    let post_supply = supply.checked_add(requested).unwrap();
                    let redeemed = mul_div_floor(requested, post_balance, post_supply).unwrap();
                    assert!(redeemed <= required);
                }
            }
        }
    }
}
