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
pub const MODE_ABOVE_QUOTED_OUTPUT: u8 = 6;

const RETAIL_ROUTER_PROGRAM_ID: Pubkey = pubkey!("6Jj9Z2madU27MEi3rxt9kbHWLnmk66u6rkQwqpR3nhgU");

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

        let (expected_router_authority, _) =
            Pubkey::find_program_address(&[b"router-config"], &RETAIL_ROUTER_PROGRAM_ID);
        require_keys_eq!(
            ctx.accounts.router_authority.key(),
            expected_router_authority,
            MockAdapterError::UnauthorizedRouter
        );

        if mode == MODE_EXCESSIVE_INPUT {
            return err!(MockAdapterError::ForcedFailure);
        }

        let actual_output = match mode {
            MODE_BELOW_QUOTED_OUTPUT => quoted_output.saturating_sub(1),
            MODE_NO_OUTPUT => 0,
            MODE_ABOVE_QUOTED_OUTPUT => quoted_output
                .checked_add(1)
                .ok_or(MockAdapterError::MathOverflow)?,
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
    /// Router-config PDA signer proves this call came through the retail router.
    pub router_authority: Signer<'info>,

    #[account(
        mut,
        token::mint = output_mint,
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
    #[msg("Swap call was not authenticated by the retail-router PDA")]
    UnauthorizedRouter,
}
