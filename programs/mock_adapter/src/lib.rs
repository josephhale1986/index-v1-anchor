use anchor_lang::prelude::*;
use anchor_lang::solana_program::program::set_return_data;
use anchor_spl::token::{self, Mint, Token, TokenAccount, TransferChecked};

declare_id!("F7xt3Vs8yNWqAxbpn4MysZFzHSb1jZSQxhi1gEcdfMLm");

pub const MODE_EXACT: u8 = 0;
pub const MODE_BELOW_QUOTED_OUTPUT: u8 = 1;
pub const MODE_EXCESSIVE_INPUT: u8 = 2;
pub const MODE_NO_OUTPUT: u8 = 3;
pub const MODE_TRANSFER_THEN_ERROR: u8 = 4;
pub const MODE_MALICIOUS_RETURN_DATA: u8 = 5;

#[program]
pub mod mock_adapter {
    use super::*;

    /// Local-validator-only deterministic adapter. The production router depends only
    /// on this narrow account/data ABI and independently verifies all token deltas.
    pub fn execute_swap(
        ctx: Context<ExecuteSwap>,
        input_amount: u64,
        quoted_output: u64,
        mode: u8,
    ) -> Result<()> {
        require!(input_amount > 0, MockAdapterError::ZeroAmount);
        require!(quoted_output > 0, MockAdapterError::ZeroAmount);

        let actual_input = if mode == MODE_EXCESSIVE_INPUT {
            input_amount
                .checked_add(1)
                .ok_or(MockAdapterError::MathOverflow)?
        } else {
            input_amount
        };

        transfer_user_input(&ctx, actual_input)?;

        let actual_output = match mode {
            MODE_BELOW_QUOTED_OUTPUT => quoted_output.saturating_sub(1),
            MODE_NO_OUTPUT => 0,
            _ => quoted_output,
        };
        if actual_output > 0 {
            transfer_pool_output(&ctx, actual_output)?;
        }

        if mode == MODE_TRANSFER_THEN_ERROR {
            return err!(MockAdapterError::ForcedFailure);
        }

        if mode == MODE_MALICIOUS_RETURN_DATA {
            set_return_data(&u64::MAX.to_le_bytes());
        } else {
            set_return_data(&actual_output.to_le_bytes());
        }
        Ok(())
    }
}

#[derive(Accounts)]
pub struct ExecuteSwap<'info> {
    pub user: Signer<'info>,

    #[account(
        mut,
        token::mint = usdc_mint,
        token::authority = user,
        constraint = user_usdc.key() != pool_usdc.key() @ MockAdapterError::AliasedAccount,
    )]
    pub user_usdc: Box<Account<'info, TokenAccount>>,
    #[account(
        mut,
        token::mint = output_mint,
        token::authority = user,
        constraint = user_output.key() != pool_output.key() @ MockAdapterError::AliasedAccount,
    )]
    pub user_output: Box<Account<'info, TokenAccount>>,

    #[account(mut, token::mint = usdc_mint, token::authority = pool_authority)]
    pub pool_usdc: Box<Account<'info, TokenAccount>>,
    #[account(mut, token::mint = output_mint, token::authority = pool_authority)]
    pub pool_output: Box<Account<'info, TokenAccount>>,

    /// CHECK: Address and signer seeds are constrained to this program's pool PDA.
    #[account(seeds = [b"pool-authority"], bump)]
    pub pool_authority: UncheckedAccount<'info>,

    pub usdc_mint: Box<Account<'info, Mint>>,
    pub output_mint: Box<Account<'info, Mint>>,
    pub token_program: Program<'info, Token>,
}

fn transfer_user_input(ctx: &Context<ExecuteSwap>, amount: u64) -> Result<()> {
    let accounts = TransferChecked {
        from: ctx.accounts.user_usdc.to_account_info(),
        mint: ctx.accounts.usdc_mint.to_account_info(),
        to: ctx.accounts.pool_usdc.to_account_info(),
        authority: ctx.accounts.user.to_account_info(),
    };
    token::transfer_checked(
        CpiContext::new(ctx.accounts.token_program.key(), accounts),
        amount,
        ctx.accounts.usdc_mint.decimals,
    )
}

fn transfer_pool_output(ctx: &Context<ExecuteSwap>, amount: u64) -> Result<()> {
    let bump = ctx.bumps.pool_authority;
    let bump_seed = [bump];
    let signer_seeds: &[&[&[u8]]] = &[&[b"pool-authority", &bump_seed]];
    let accounts = TransferChecked {
        from: ctx.accounts.pool_output.to_account_info(),
        mint: ctx.accounts.output_mint.to_account_info(),
        to: ctx.accounts.user_output.to_account_info(),
        authority: ctx.accounts.pool_authority.to_account_info(),
    };
    token::transfer_checked(
        CpiContext::new(ctx.accounts.token_program.key(), accounts).with_signer(signer_seeds),
        amount,
        ctx.accounts.output_mint.decimals,
    )
}

#[error_code]
pub enum MockAdapterError {
    #[msg("Amount must be greater than zero")]
    ZeroAmount,
    #[msg("Arithmetic overflow")]
    MathOverflow,
    #[msg("Mock adapter forced a failure after transfers")]
    ForcedFailure,
    #[msg("Mutable token accounts must not alias")]
    AliasedAccount,
}
