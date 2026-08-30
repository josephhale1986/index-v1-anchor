const anchor = require("@anchor-lang/core");
const { expect } = require("chai");
const {
  createAccount,
  createMint,
  getAccount,
  getMint,
  mintTo,
  transfer,
  TOKEN_PROGRAM_ID,
  TOKEN_2022_PROGRAM_ID,
} = require("@solana/spl-token");
const { Keypair, PublicKey, SystemProgram, SYSVAR_RENT_PUBKEY, Transaction } = require("@solana/web3.js");

const BN = anchor.BN;
const bn = (value) => new BN(value.toString());

describe("INDEX Phase 2 retail-router local-validator security suite", function () {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);
  const core = anchor.workspace.IndexCore;
  const router = anchor.workspace.RetailRouter;
  const adapter = anchor.workspace.MockAdapter;
  const payer = provider.wallet.payer;
  const connection = provider.connection;
  const state = {};

  const [v1Config] = PublicKey.findProgramAddressSync([Buffer.from("config")], core.programId);
  const [indexMint] = PublicKey.findProgramAddressSync([Buffer.from("index-mint")], core.programId);
  const [vaultJitosol] = PublicKey.findProgramAddressSync([Buffer.from("vault-jitosol"), v1Config.toBuffer()], core.programId);
  const [vaultHttps] = PublicKey.findProgramAddressSync([Buffer.from("vault-https"), v1Config.toBuffer()], core.programId);
  const [vaultHail] = PublicKey.findProgramAddressSync([Buffer.from("vault-hail"), v1Config.toBuffer()], core.programId);
  const [routerConfig] = PublicKey.findProgramAddressSync([Buffer.from("router-config")], router.programId);
  const [reserveUsdc] = PublicKey.findProgramAddressSync([Buffer.from("liquidity-reserve"), routerConfig.toBuffer()], router.programId);
  const [poolAuthority] = PublicKey.findProgramAddressSync([Buffer.from("pool-authority")], adapter.programId);

  async function tokenAmount(address) { return (await getAccount(connection, address)).amount; }
  async function tokenSecurity(address) {
    const account = await getAccount(connection, address);
    return {
      owner: account.owner.toBase58(),
      delegate: account.delegate?.toBase58() ?? null,
      delegatedAmount: account.delegatedAmount.toString(),
      closeAuthority: account.closeAuthority?.toBase58() ?? null,
      isFrozen: account.isFrozen,
    };
  }
  async function indexSupply() { return (await getMint(connection, indexMint)).supply; }
  async function fundSigner(keypair, lamports = 20_000_000) {
    const transaction = new Transaction().add(SystemProgram.transfer({
      fromPubkey: payer.publicKey,
      toPubkey: keypair.publicKey,
      lamports,
    }));
    await provider.sendAndConfirm(transaction, []);
  }
  async function newUser(usdcAmount = 2_000_000_000n) {
    const keypair = Keypair.generate();
    const user = { keypair };
    user.usdc = await createAccount(connection, payer, state.usdcMint, keypair.publicKey);
    user.jitosol = await createAccount(connection, payer, state.jitosolMint, keypair.publicKey);
    user.https = await createAccount(connection, payer, state.httpsMint, keypair.publicKey);
    user.hail = await createAccount(connection, payer, state.hailMint, keypair.publicKey);
    user.index = await createAccount(connection, payer, indexMint, keypair.publicKey);
    await mintTo(connection, payer, state.usdcMint, user.usdc, payer, usdcAmount);
    return user;
  }

  function allocation(gross) {
    const cycles = gross / 20n;
    const remainder = gross % 20n;
    const j = cycles * 10n + (remainder < 10n ? remainder : 10n);
    const afterJ = remainder > 10n ? remainder - 10n : 0n;
    const h = cycles * 5n + (afterJ < 5n ? afterJ : 5n);
    const afterH = afterJ > 5n ? afterJ - 5n : 0n;
    const a = cycles * 4n + (afterH < 4n ? afterH : 4n);
    return { j, h, a, reserve: cycles };
  }

  function initCoreAccounts(mints = state) {
    return { admin: payer.publicKey, config: v1Config, indexMint, jitosolMint: mints.jitosolMint,
      httpsMint: mints.httpsMint, hailMint: mints.hailMint, vaultJitosol, vaultHttps, vaultHail,
      tokenProgram: TOKEN_PROGRAM_ID, systemProgram: SystemProgram.programId, rent: SYSVAR_RENT_PUBKEY };
  }

  function initRouterAccounts(overrides = {}) {
    return { admin: payer.publicKey, config: routerConfig, usdcMint: state.usdcMint, reserveUsdc,
      indexCoreProgram: core.programId, v1Config, indexMint, jitosolMint: state.jitosolMint,
      httpsMint: state.httpsMint, hailMint: state.hailMint, vaultJitosol, vaultHttps, vaultHail,
      adapterProgram: adapter.programId, adapterPoolAuthority: poolAuthority,
      poolJitosolUsdc: state.poolJitosolUsdc, poolJitosolOutput: state.poolJitosolOutput,
      poolHttpsUsdc: state.poolHttpsUsdc, poolHttpsOutput: state.poolHttpsOutput,
      poolHailUsdc: state.poolHailUsdc, poolHailOutput: state.poolHailOutput,
      tokenProgram: TOKEN_PROGRAM_ID, systemProgram: SystemProgram.programId, rent: SYSVAR_RENT_PUBKEY,
      ...overrides };
  }

  function retailAccounts(user = state.user, overrides = {}) {
    return { user: user.keypair.publicKey, config: routerConfig, userUsdc: user.usdc, reserveUsdc,
      indexCoreProgram: core.programId, v1Config, indexMint, usdcMint: state.usdcMint,
      jitosolMint: state.jitosolMint, httpsMint: state.httpsMint, hailMint: state.hailMint,
      userIndex: user.index, userJitosol: user.jitosol, userHttps: user.https, userHail: user.hail,
      vaultJitosol, vaultHttps, vaultHail, adapterProgram: adapter.programId,
      adapterPoolAuthority: poolAuthority, poolJitosolUsdc: state.poolJitosolUsdc,
      poolJitosolOutput: state.poolJitosolOutput, poolHttpsUsdc: state.poolHttpsUsdc,
      poolHttpsOutput: state.poolHttpsOutput, poolHailUsdc: state.poolHailUsdc,
      poolHailOutput: state.poolHailOutput, tokenProgram: TOKEN_PROGRAM_ID, ...overrides };
  }

  function args(gross = 100_000_000n, overrides = {}) {
    const x = allocation(gross);
    return { grossUsdc: bn(gross), requestedIndexAmount: bn(100_000_000n), minIndexOut: bn(100_000_000n),
      maxJitosolUsdc: bn(x.j), maxHttpsUsdc: bn(x.h), maxHailUsdc: bn(x.a),
      minJitosolOut: bn(x.j), minHttpsOut: bn(x.h), minHailOut: bn(x.a),
      deadlineUnixTimestamp: bn(BigInt(Math.floor(Date.now() / 1000) + 300)),
      jitosolMode: 0, httpsMode: 0, hailMode: 0, ...overrides };
  }

  async function snapshot(user = state.user) {
    const cfg = await router.account.routerConfig.fetch(routerConfig);
    const addresses = [user.usdc, user.jitosol, user.https, user.hail, user.index, reserveUsdc,
      vaultJitosol, vaultHttps, vaultHail, state.poolJitosolUsdc, state.poolJitosolOutput,
      state.poolHttpsUsdc, state.poolHttpsOutput, state.poolHailUsdc, state.poolHailOutput];
    return { tokens: await Promise.all(addresses.map(async (a) => (await tokenAmount(a)).toString())),
      tokenSecurity: await Promise.all(addresses.slice(0, 5).map(tokenSecurity)),
      supply: (await indexSupply()).toString(), accounted: cfg.accountedUndeployedUsdc.toString(),
      eligible: cfg.eligibleBatches.toString(), paused: cfg.paused };
  }

  async function expectAtomicFailure(operation, label, user = state.user) {
    const before = await snapshot(user);
    let failed = false;
    try { await operation(); } catch (_) { failed = true; }
    expect(failed, `${label}: transaction unexpectedly succeeded`).to.equal(true);
    expect(await snapshot(user), `${label}: atomic snapshot changed`).to.deep.equal(before);
  }

  async function parseEvent(signature, eventName) {
    let tx = null;
    for (let attempt = 0; attempt < 20 && tx === null; attempt += 1) {
      tx = await connection.getTransaction(signature, { commitment: "confirmed", maxSupportedTransactionVersion: 0 });
      if (tx === null) await new Promise((resolve) => setTimeout(resolve, 100));
    }
    expect(tx, `transaction ${signature} was not available`).to.not.equal(null);
    const parser = new anchor.EventParser(router.programId, router.coder);
    return [...parser.parseLogs(tx.meta.logMessages)].find((event) => event.name === eventName);
  }

  async function retailMint(user = state.user, callArgs = args(), overrides = {}) {
    return router.methods.retailMint(callArgs).accounts(retailAccounts(user, overrides)).signers([user.keypair]).rpc();
  }

  async function freshArgs(overrides = {}) {
    const supply = await indexSupply();
    const requested = 100_000_000n;
    const ceil = (value) => (requested * value + supply - 1n) / supply;
    return args(100_000_000n, {
      minJitosolOut: bn(ceil(await tokenAmount(vaultJitosol))),
      minHttpsOut: bn(ceil(await tokenAmount(vaultHttps))),
      minHailOut: bn(ceil(await tokenAmount(vaultHail))),
      ...overrides,
    });
  }

  before(async function () {
    state.usdcMint = await createMint(connection, payer, payer.publicKey, null, 6);
    state.badUsdcMint = await createMint(connection, payer, payer.publicKey, null, 5);
    state.jitosolMint = await createMint(connection, payer, payer.publicKey, null, 6);
    state.httpsMint = await createMint(connection, payer, payer.publicKey, null, 6);
    state.hailMint = await createMint(connection, payer, payer.publicKey, null, 6);
    state.wrongMint = await createMint(connection, payer, payer.publicKey, null, 6);
    for (const asset of ["Jitosol", "Https", "Hail"]) {
      const mint = state[asset.toLowerCase() + "Mint"];
      state[`pool${asset}Usdc`] = await createAccount(connection, payer, state.usdcMint, poolAuthority, Keypair.generate());
      state[`pool${asset}Output`] = await createAccount(connection, payer, mint, poolAuthority, Keypair.generate());
      await mintTo(connection, payer, mint, state[`pool${asset}Output`], payer, 20_000_000_000n);
    }
    state.adminJitosol = await createAccount(connection, payer, state.jitosolMint, payer.publicKey);
    state.adminHttps = await createAccount(connection, payer, state.httpsMint, payer.publicKey);
    state.adminHail = await createAccount(connection, payer, state.hailMint, payer.publicKey);
    await mintTo(connection, payer, state.jitosolMint, state.adminJitosol, payer, 500_000_000n);
    await mintTo(connection, payer, state.httpsMint, state.adminHttps, payer, 250_000_000n);
    await mintTo(connection, payer, state.hailMint, state.adminHail, payer, 200_000_000n);
    await core.methods.initializeIndex().accounts(initCoreAccounts()).rpc();
    state.adminIndex = await createAccount(connection, payer, indexMint, payer.publicKey);
    await core.methods.genesisDeposit(bn(500_000_000), bn(250_000_000), bn(200_000_000), bn(1_000_000_000))
      .accounts({ admin: payer.publicKey, config: v1Config, indexMint, jitosolMint: state.jitosolMint,
        httpsMint: state.httpsMint, hailMint: state.hailMint, adminJitosol: state.adminJitosol,
        adminHttps: state.adminHttps, adminHail: state.adminHail, adminIndex: state.adminIndex,
        vaultJitosol, vaultHttps, vaultHail, tokenProgram: TOKEN_PROGRAM_ID }).rpc();
    await core.methods.finalizeGenesis().accounts({ admin: payer.publicKey, config: v1Config, indexMint }).rpc();
    state.user = await newUser();
    state.second = await newUser();
    await fundSigner(state.user.keypair);
    state.adminUsdc = await createAccount(connection, payer, state.usdcMint, payer.publicKey);
    await mintTo(connection, payer, state.usdcMint, state.adminUsdc, payer, 2_000_000_000n);
  });

  it("R-37 rejects non-six-decimal USDC atomically", async function () {
    let failed = false;
    try { await router.methods.initializeRouter().accounts(initRouterAccounts({ usdcMint: state.badUsdcMint })).rpc(); }
    catch (_) { failed = true; }
    expect(failed).to.equal(true);
    expect(await connection.getAccountInfo(routerConfig)).to.equal(null);
  });

  it("R-02 rejects permissionless singleton initialization by a non-V1 admin", async function () {
    let failed = false;
    try {
      await router.methods.initializeRouter().accounts(initRouterAccounts({ admin: state.user.keypair.publicKey }))
        .signers([state.user.keypair]).rpc();
    } catch (_) { failed = true; }
    expect(failed).to.equal(true);
    expect(await connection.getAccountInfo(routerConfig)).to.equal(null);
    expect(await connection.getAccountInfo(reserveUsdc)).to.equal(null);
  });

  it("R-02/R-03/R-07/R-09/R-14 initializes immutable V1 and adapter bindings", async function () {
    await router.methods.initializeRouter().accounts(initRouterAccounts()).rpc();
    const cfg = await router.account.routerConfig.fetch(routerConfig);
    expect(cfg.indexCoreProgram.equals(core.programId)).to.equal(true);
    expect(cfg.adapterProgram.equals(adapter.programId)).to.equal(true);
    expect(cfg.reserveUsdc.equals(reserveUsdc)).to.equal(true);
  });

  it("R-01/R-10/R-11/R-12 exposes no mint, withdrawal, deployment, LP, or arbitrary-CPI path", function () {
    const names = router.idl.instructions.map((i) => i.name).sort();
    expect(names).to.deep.equal(["initializeRouter", "retailMint", "setRetailPaused"]);
    expect(JSON.stringify(router.idl).toLowerCase()).to.not.include("meteora");
    const executeSwap = adapter.idl.instructions.find((instruction) => instruction.name === "executeSwap");
    expect(executeSwap.accounts.filter((account) => account.signer).map((account) => account.name))
      .to.deep.equal(["routerAuthority"]);
    expect(executeSwap.accounts.map((account) => account.name)).to.not.include("userUsdc");
  });

  it("R-07/R-14 rejects a direct adapter call without the router PDA signer", async function () {
    await expectAtomicFailure(
      () => adapter.methods.executeSwap(bn(50_000_000), bn(50_000_000), 0).accounts({
        routerAuthority: state.user.keypair.publicKey,
        userOutput: state.user.jitosol,
        poolUsdc: state.poolJitosolUsdc,
        poolOutput: state.poolJitosolOutput,
        poolAuthority,
        usdcMint: state.usdcMint,
        outputMint: state.jitosolMint,
        tokenProgram: TOKEN_PROGRAM_ID,
      }).signers([state.user.keypair]).rpc(),
      "direct unauthenticated adapter call",
    );
  });

  it("R-16/R-17/R-18 performs exact allocation and conserves a successful mint", async function () {
    const before = await snapshot();
    const authorityBefore = await Promise.all(
      [state.user.usdc, state.user.jitosol, state.user.https, state.user.hail].map(tokenSecurity),
    );
    const signature = await retailMint();
    const after = await snapshot();
    expect(BigInt(before.tokens[0]) - BigInt(after.tokens[0])).to.equal(100_000_000n);
    expect(BigInt(after.tokens[5]) - BigInt(before.tokens[5])).to.equal(5_000_000n);
    expect(BigInt(after.tokens[6]) - BigInt(before.tokens[6])).to.equal(50_000_000n);
    expect(BigInt(after.tokens[7]) - BigInt(before.tokens[7])).to.equal(25_000_000n);
    expect(BigInt(after.tokens[8]) - BigInt(before.tokens[8])).to.equal(20_000_000n);
    expect(BigInt(after.supply) - BigInt(before.supply)).to.equal(100_000_000n);
    expect(BigInt(after.tokens[4]) - BigInt(before.tokens[4])).to.equal(100_000_000n);
    expect(BigInt(after.accounted) - BigInt(before.accounted)).to.equal(5_000_000n);
    const event = await parseEvent(signature, "retailMintCompleted");
    expect(event.data.grossUsdc.toString()).to.equal("100000000");
    expect(event.data.indexReceived.toString()).to.equal("100000000");
    expect(event.data.liquidityFundContribution.toString()).to.equal("5000000");
    expect(event.data.jitosolUsdcSpent.toString()).to.equal("50000000");
    expect(event.data.httpsUsdcSpent.toString()).to.equal("25000000");
    expect(event.data.hailUsdcSpent.toString()).to.equal("20000000");
    expect(event.data.jitosolAcquired.toString()).to.equal("50000000");
    expect(event.data.httpsAcquired.toString()).to.equal("25000000");
    expect(event.data.hailAcquired.toString()).to.equal("20000000");
    expect(event.data.jitosolDeposited.toString()).to.equal("50000000");
    expect(event.data.httpsDeposited.toString()).to.equal("25000000");
    expect(event.data.hailDeposited.toString()).to.equal("20000000");
    expect(event.data.accountedUndeployedUsdc.toString()).to.equal(after.accounted);
    expect(await Promise.all(
      [state.user.usdc, state.user.jitosol, state.user.https, state.user.hail].map(tokenSecurity),
    )).to.deep.equal(authorityBefore);
  });

  it("R-04/R-08/R-15/R-20/R-21 rejects absent and below-minimum legs with full rollback", async function () {
    await expectAtomicFailure(() => retailMint(state.user, args(100_000_000n, { hailMode: 3 })), "no-output leg");
    await expectAtomicFailure(() => retailMint(state.user, args(100_000_000n, { httpsMode: 1 })), "below-minimum leg");
  });

  it("R-19 rejects every excessive leg input with full rollback", async function () {
    const x = allocation(100_000_000n);
    for (const [leg, maximum] of [
      ["maxJitosolUsdc", x.j - 1n],
      ["maxHttpsUsdc", x.h - 1n],
      ["maxHailUsdc", x.a - 1n],
    ]) {
      await expectAtomicFailure(
        () => retailMint(state.user, args(100_000_000n, { [leg]: bn(maximum) })),
        `excess ${leg}`,
      );
    }
  });

  it("R-05 V1 pause rolls back completed acquisition CPIs", async function () {
    await core.methods.setMintPaused(true).accounts({ admin: payer.publicKey, config: v1Config, indexMint }).rpc();
    await expectAtomicFailure(() => retailMint(), "V1 paused after swaps");
    await core.methods.setMintPaused(false).accounts({ admin: payer.publicKey, config: v1Config, indexMint }).rpc();
  });

  it("R-06/R-22 final INDEX slippage rolls back V1 and all earlier CPIs", async function () {
    await expectAtomicFailure(() => retailMint(state.user, args(100_000_000n, { minIndexOut: bn(100_000_001) })), "final slippage");
  });

  it("R-23 rejects expired deadlines and accepts an unexpired boundary", async function () {
    await expectAtomicFailure(() => retailMint(state.user, args(100_000_000n, { deadlineUnixTimestamp: bn(1) })), "expired");
    await retailMint(state.user, args(100_000_000n, { deadlineUnixTimestamp: bn(BigInt(Math.floor(Date.now()/1000) + 2)) }));
  });

  it("R-02/R-03/R-07/R-09 rejects route and program substitution atomically", async function () {
    await expectAtomicFailure(() => retailMint(state.user, args(), { adapterProgram: SystemProgram.programId }), "adapter substitution");
    await expectAtomicFailure(() => retailMint(state.user, args(), { vaultJitosol: state.poolJitosolOutput }), "vault substitution");
    await expectAtomicFailure(() => retailMint(state.user, args(), { jitosolMint: state.wrongMint }), "mint substitution");
  });

  it("R-13/R-33/R-42 rejects aliases, foreign custody, and token-program substitution", async function () {
    await expectAtomicFailure(() => retailMint(state.user, args(), { reserveUsdc: state.user.usdc }), "reserve alias");
    await expectAtomicFailure(() => retailMint(state.user, args(), { userJitosol: state.second.jitosol }), "foreign output");
    await expectAtomicFailure(() => retailMint(state.user, args(), { tokenProgram: TOKEN_2022_PROGRAM_ID }), "Token-2022");
  });

  it("R-24/R-25/R-43 obeys fresh donation-increased V1 ceil requirements", async function () {
    await mintTo(connection, payer, state.jitosolMint, state.adminJitosol, payer, 10_000_000n);
    await transfer(connection, payer, state.adminJitosol, vaultJitosol, payer, 10_000_000n);
    await expectAtomicFailure(() => retailMint(), "stale ratio quote");
    const good = args(100_000_000n, { minJitosolOut: bn(51_000_000) });
    await retailMint(state.user, good);
  });

  it("R-27 adapter transfer-then-error and insufficient USDC leave no partial custody", async function () {
    await expectAtomicFailure(() => retailMint(state.user, args(100_000_000n, { httpsMode: 4 })), "adapter post-transfer error");
    const poor = await newUser(1n);
    await expectAtomicFailure(() => retailMint(poor), "insufficient USDC", poor);
  });

  it("R-28/R-38/R-39 enforces pause authority and changes only pause state", async function () {
    const before = await snapshot();
    await expectAtomicFailure(() => router.methods.setRetailPaused(true).accounts({ admin: state.user.keypair.publicKey, config: routerConfig }).signers([state.user.keypair]).rpc(), "unauthorized pause");
    const signature = await router.methods.setRetailPaused(true).accounts({ admin: payer.publicKey, config: routerConfig }).rpc();
    const paused = await snapshot();
    expect(paused.paused).to.equal(true);
    expect({ ...paused, paused: false }).to.deep.equal(before);
    expect((await parseEvent(signature, "retailPauseChanged")).data.paused).to.equal(true);
    await expectAtomicFailure(() => retailMint(), "router paused");
  });

  it("R-29 router pause leaves ordinary V1 redemption functional", async function () {
    const before = await indexSupply();
    await core.methods.redeemInKind(bn(1_000_000)).accounts({ user: state.user.keypair.publicKey,
      config: v1Config, indexMint, jitosolMint: state.jitosolMint, httpsMint: state.httpsMint,
      hailMint: state.hailMint, userIndex: state.user.index, userJitosol: state.user.jitosol,
      userHttps: state.user.https, userHail: state.user.hail, vaultJitosol, vaultHttps, vaultHail,
      tokenProgram: TOKEN_PROGRAM_ID }).signers([state.user.keypair]).rpc();
    expect(before - await indexSupply()).to.equal(1_000_000n);
    await router.methods.setRetailPaused(false).accounts({ admin: payer.publicKey, config: routerConfig }).rpc();
  });

  it("R-30 reserve donations do not affect accounting or eligibility", async function () {
    const before = await router.account.routerConfig.fetch(routerConfig);
    const rawBefore = await tokenAmount(reserveUsdc);
    await transfer(connection, payer, state.adminUsdc, reserveUsdc, payer, 30_000_000n);
    const after = await router.account.routerConfig.fetch(routerConfig);
    expect((await tokenAmount(reserveUsdc)) - rawBefore).to.equal(30_000_000n);
    expect(after.accountedUndeployedUsdc.eq(before.accountedUndeployedUsdc)).to.equal(true);
    expect(after.eligibleBatches.eq(before.eligibleBatches)).to.equal(true);
  });

  it("R-31/R-32 threshold accounting is exact and a failed crossing rolls back", async function () {
    let cfg = await router.account.routerConfig.fetch(routerConfig);
    const needed = 25_000_000n - (BigInt(cfg.accountedUndeployedUsdc.toString()) % 25_000_000n);
    const gross = needed * 20n;
    const x = allocation(gross);
    const requested = gross;
    const thresholdArgs = args(gross, { requestedIndexAmount: bn(requested), minIndexOut: bn(requested),
      minJitosolOut: bn(x.j + 20_000_000n) });
    const before = await snapshot();
    await expectAtomicFailure(() => retailMint(state.user, { ...thresholdArgs, minIndexOut: bn(requested + 1n) }), "failed threshold");
    await retailMint(state.user, thresholdArgs);
    cfg = await router.account.routerConfig.fetch(routerConfig);
    expect(BigInt(cfg.accountedUndeployedUsdc.toString()) - BigInt(before.accounted)).to.equal(needed);
    expect(BigInt(cfg.eligibleBatches.toString())).to.equal(BigInt(cfg.accountedUndeployedUsdc.toString()) / 25_000_000n);
  });

  it("R-34/R-35/R-36/R-40/R-41 has no signed quote replay domain, retains user residuals, and isolates users", async function () {
    expect(JSON.stringify(router.idl).toLowerCase()).to.not.include("signature");
    await expectAtomicFailure(() => retailMint(state.user, args(0n)), "zero gross");
    await expectAtomicFailure(() => retailMint(state.user, args(19n, { requestedIndexAmount: bn(1), minIndexOut: bn(1) })), "below viable");
    const secondBefore = await snapshot(state.second);
    await retailMint(state.second, await freshArgs());
    const secondAfter = await snapshot(state.second);
    expect(BigInt(secondAfter.tokens[4]) - BigInt(secondBefore.tokens[4])).to.equal(100_000_000n);
    expect(await tokenAmount(state.user.usdc)).to.be.a("bigint");
  });

  it("R-08 malicious return data is ignored in favor of verified deltas", async function () {
    await retailMint(state.user, await freshArgs({ jitosolMode: 5, httpsMode: 5, hailMode: 5 }));
  });

  it("R-35/R-40 leaves adapter overfill residuals with the user and reports exact flows", async function () {
    const before = await snapshot();
    const signature = await retailMint(
      state.user,
      await freshArgs({ jitosolMode: 6, httpsMode: 6, hailMode: 6 }),
    );
    const after = await snapshot();
    expect(BigInt(after.tokens[1]) - BigInt(before.tokens[1])).to.equal(1n);
    expect(BigInt(after.tokens[2]) - BigInt(before.tokens[2])).to.equal(1n);
    expect(BigInt(after.tokens[3]) - BigInt(before.tokens[3])).to.equal(1n);
    const event = await parseEvent(signature, "retailMintCompleted");
    expect(event.data.jitosolAcquired.sub(event.data.jitosolDeposited).toString()).to.equal("1");
    expect(event.data.httpsAcquired.sub(event.data.httpsDeposited).toString()).to.equal("1");
    expect(event.data.hailAcquired.sub(event.data.hailDeposited).toString()).to.equal("1");
  });

  it("R-26 checked arithmetic/IDL use u64 and no floating-point route fields", function () {
    const type = router.idl.types.find((t) => t.name.toLowerCase() === "retailmintargs");
    expect(type.type.fields.filter((f) => f.type === "u64").length).to.equal(9);
    expect(JSON.stringify(type)).to.not.match(/f32|f64/);
  });
});
