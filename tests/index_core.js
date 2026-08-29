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
} = require("@solana/spl-token");
const {
  Keypair,
  PublicKey,
  SystemProgram,
  SYSVAR_RENT_PUBKEY,
  Transaction,
} = require("@solana/web3.js");

const BN = anchor.BN;

describe("INDEX V1 core local-validator security suite", function () {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);
  const program = anchor.workspace.IndexCore;
  const payer = provider.wallet.payer;
  const connection = provider.connection;

  const [config] = PublicKey.findProgramAddressSync(
    [Buffer.from("config")],
    program.programId,
  );
  const [indexMint] = PublicKey.findProgramAddressSync(
    [Buffer.from("index-mint")],
    program.programId,
  );
  const [vaultJitosol] = PublicKey.findProgramAddressSync(
    [Buffer.from("vault-jitosol"), config.toBuffer()],
    program.programId,
  );
  const [vaultHttps] = PublicKey.findProgramAddressSync(
    [Buffer.from("vault-https"), config.toBuffer()],
    program.programId,
  );
  const [vaultHail] = PublicKey.findProgramAddressSync(
    [Buffer.from("vault-hail"), config.toBuffer()],
    program.programId,
  );

  const state = {};

  async function expectFailure(promise, label) {
    try {
      await promise;
      expect.fail(`${label}: transaction unexpectedly succeeded`);
    } catch (error) {
      expect(String(error)).to.not.include("transaction unexpectedly succeeded");
    }
  }

  async function fund(keypair, lamports = 20_000_000) {
    const tx = new Transaction().add(
      SystemProgram.transfer({
        fromPubkey: payer.publicKey,
        toPubkey: keypair.publicKey,
        lamports,
      }),
    );
    await provider.sendAndConfirm(tx, []);
  }

  async function amount(address) {
    return (await getAccount(connection, address)).amount;
  }

  async function supply() {
    return (await getMint(connection, indexMint)).supply;
  }

  function ceilDiv(a, b) {
    return (a + b - 1n) / b;
  }

  async function parseEvent(signature, eventName) {
    let transaction = null;
    for (let attempt = 0; attempt < 20 && transaction === null; attempt += 1) {
      transaction = await connection.getTransaction(signature, {
        commitment: "confirmed",
        maxSupportedTransactionVersion: 0,
      });
      if (transaction === null) {
        await new Promise((resolve) => setTimeout(resolve, 100));
      }
    }
    expect(transaction, `transaction ${signature} was not available`).to.not.equal(null);
    const parser = new anchor.EventParser(program.programId, program.coder);
    return [...parser.parseLogs(transaction.meta.logMessages)].find(
      (event) => event.name === eventName,
    );
  }

  function initializeAccounts(mints) {
    return {
      admin: payer.publicKey,
      config,
      indexMint,
      jitosolMint: mints.jitosol,
      httpsMint: mints.https,
      hailMint: mints.hail,
      vaultJitosol,
      vaultHttps,
      vaultHail,
      tokenProgram: TOKEN_PROGRAM_ID,
      systemProgram: SystemProgram.programId,
      rent: SYSVAR_RENT_PUBKEY,
    };
  }

  function genesisAccounts() {
    return {
      admin: payer.publicKey,
      config,
      indexMint,
      jitosolMint: state.jitosolMint,
      httpsMint: state.httpsMint,
      hailMint: state.hailMint,
      adminJitosol: state.adminJitosol,
      adminHttps: state.adminHttps,
      adminHail: state.adminHail,
      adminIndex: state.adminIndex,
      vaultJitosol,
      vaultHttps,
      vaultHail,
      tokenProgram: TOKEN_PROGRAM_ID,
    };
  }

  function userAccounts(user = state.user, overrides = {}) {
    return {
      user: user.keypair.publicKey,
      config,
      indexMint,
      jitosolMint: state.jitosolMint,
      httpsMint: state.httpsMint,
      hailMint: state.hailMint,
      userJitosol: user.jitosol,
      userHttps: user.https,
      userHail: user.hail,
      userIndex: user.index,
      vaultJitosol,
      vaultHttps,
      vaultHail,
      tokenProgram: TOKEN_PROGRAM_ID,
      ...overrides,
    };
  }

  before(async function () {
    state.jitosolMint = await createMint(connection, payer, payer.publicKey, null, 6);
    state.httpsMint = await createMint(connection, payer, payer.publicKey, null, 6);
    state.hailMint = await createMint(connection, payer, payer.publicKey, null, 6);
    state.wrongMint = await createMint(connection, payer, payer.publicKey, null, 6);

    state.adminJitosol = await createAccount(connection, payer, state.jitosolMint, payer.publicKey);
    state.adminHttps = await createAccount(connection, payer, state.httpsMint, payer.publicKey);
    state.adminHail = await createAccount(connection, payer, state.hailMint, payer.publicKey);

    await mintTo(connection, payer, state.jitosolMint, state.adminJitosol, payer, 10_000_000n);
    await mintTo(connection, payer, state.httpsMint, state.adminHttps, payer, 10_000_000n);
    await mintTo(connection, payer, state.hailMint, state.adminHail, payer, 10_000_000n);

    for (const name of ["user", "poor", "attacker"]) {
      const keypair = Keypair.generate();
      await fund(keypair);
      state[name] = {
        keypair,
        jitosol: await createAccount(connection, payer, state.jitosolMint, keypair.publicKey),
        https: await createAccount(connection, payer, state.httpsMint, keypair.publicKey),
        hail: await createAccount(connection, payer, state.hailMint, keypair.publicKey),
      };
      await mintTo(connection, payer, state.jitosolMint, state[name].jitosol, payer, 10_000_000n);
      await mintTo(connection, payer, state.httpsMint, state[name].https, payer, 10_000_000n);
      if (name !== "poor") {
        await mintTo(connection, payer, state.hailMint, state[name].hail, payer, 10_000_000n);
      }
    }
  });

  it("S-19 rejects aliased constituent mints during initialization", async function () {
    await expectFailure(
      program.methods
        .initializeIndex()
        .accounts(
          initializeAccounts({
            jitosol: state.jitosolMint,
            https: state.jitosolMint,
            hail: state.hailMint,
          }),
        )
        .rpc(),
      "aliased constituent mints",
    );
    expect(await connection.getAccountInfo(config)).to.equal(null);
  });

  it("initializes once with distinct immutable mints and a PDA mint authority", async function () {
    await program.methods
      .initializeIndex()
      .accounts(
        initializeAccounts({
          jitosol: state.jitosolMint,
          https: state.httpsMint,
          hail: state.hailMint,
        }),
      )
      .rpc();

    state.adminIndex = await createAccount(connection, payer, indexMint, payer.publicKey);
    for (const name of ["user", "poor", "attacker"]) {
      state[name].index = await createAccount(
        connection,
        payer,
        indexMint,
        state[name].keypair.publicKey,
      );
    }

    const mint = await getMint(connection, indexMint);
    expect(mint.mintAuthority.equals(indexMint)).to.equal(true);
    expect(mint.freezeAuthority).to.equal(null);
    expect(mint.supply).to.equal(0n);

    const account = await program.account.indexConfig.fetch(config);
    expect(account.jitosolMint.equals(state.jitosolMint)).to.equal(true);
    expect(account.httpsMint.equals(state.httpsMint)).to.equal(true);
    expect(account.hailMint.equals(state.hailMint)).to.equal(true);
    expect(account.genesisFinalized).to.equal(false);
  });

  it("duplicate PDA initialization fails", async function () {
    await expectFailure(
      program.methods
        .initializeIndex()
        .accounts(
          initializeAccounts({
            jitosol: state.jitosolMint,
            https: state.httpsMint,
            hail: state.hailMint,
          }),
        )
        .rpc(),
      "duplicate initialization",
    );
  });

  it("S-01/S-09 arbitrary wallets cannot invoke SPL mint_to with the INDEX PDA", async function () {
    await expectFailure(
      mintTo(
        connection,
        state.attacker.keypair,
        indexMint,
        state.attacker.index,
        state.attacker.keypair,
        1n,
      ),
      "unauthorized SPL mint",
    );
    expect(await supply()).to.equal(0n);
  });

  it("finalization before funded genesis fails", async function () {
    await expectFailure(
      program.methods
        .finalizeGenesis()
        .accounts({ admin: payer.publicKey, config, indexMint })
        .rpc(),
      "unfunded finalization",
    );
  });

  it("S-21 rejects every zero genesis argument without moving backing", async function () {
    const before = [await amount(state.adminJitosol), await amount(state.adminHttps), await amount(state.adminHail)];
    for (const args of [
      [0, 250, 200, 1000],
      [500, 0, 200, 1000],
      [500, 250, 0, 1000],
      [500, 250, 200, 0],
    ]) {
      await expectFailure(
        program.methods
          .genesisDeposit(...args.map((value) => new BN(value)))
          .accounts(genesisAccounts())
          .rpc(),
        "zero genesis argument",
      );
    }
    expect([await amount(state.adminJitosol), await amount(state.adminHttps), await amount(state.adminHail)]).to.deep.equal(before);
    expect(await supply()).to.equal(0n);
  });

  it("backing enters atomically before genesis supply and event fields match", async function () {
    const signature = await program.methods
      .genesisDeposit(new BN(500), new BN(250), new BN(200), new BN(1000))
      .accounts(genesisAccounts())
      .rpc();

    expect([await amount(vaultJitosol), await amount(vaultHttps), await amount(vaultHail)]).to.deep.equal([500n, 250n, 200n]);
    expect(await supply()).to.equal(1000n);
    const event = await parseEvent(signature, "genesisDeposited");
    expect(event.data.jitosolAmount.toString()).to.equal("500");
    expect(event.data.httpsAmount.toString()).to.equal("250");
    expect(event.data.hailAmount.toString()).to.equal("200");
    expect(event.data.indexMinted.toString()).to.equal("1000");
  });

  it("S-04 rejects a second genesis and public mint remains blocked before finalization", async function () {
    await expectFailure(
      program.methods
        .genesisDeposit(new BN(1), new BN(1), new BN(1), new BN(1))
        .accounts(genesisAccounts())
        .rpc(),
      "second genesis",
    );
    await expectFailure(
      program.methods
        .mintInKind(new BN(1))
        .accounts(userAccounts())
        .signers([state.user.keypair])
        .rpc(),
      "mint before finalization",
    );
  });

  it("S-06 finalizes irreversibly; repeat finalization and post-finalization genesis fail", async function () {
    await program.methods
      .finalizeGenesis()
      .accounts({ admin: payer.publicKey, config, indexMint })
      .rpc();
    expect((await program.account.indexConfig.fetch(config)).genesisFinalized).to.equal(true);

    await expectFailure(
      program.methods.finalizeGenesis().accounts({ admin: payer.publicKey, config, indexMint }).rpc(),
      "repeated finalization",
    );
    await expectFailure(
      program.methods
        .genesisDeposit(new BN(1), new BN(1), new BN(1), new BN(1))
        .accounts(genesisAccounts())
        .rpc(),
      "post-finalization genesis",
    );
  });

  it("S-07/S-08 rejects wrong constituent, INDEX mint, and token-account substitution", async function () {
    const wrongIndex = await createMint(connection, payer, payer.publicKey, null, 6);
    const wrongIndexAccount = await createAccount(connection, payer, wrongIndex, state.user.keypair.publicKey);
    await expectFailure(
      program.methods
        .mintInKind(new BN(1))
        .accounts(userAccounts(state.user, { jitosolMint: state.wrongMint }))
        .signers([state.user.keypair])
        .rpc(),
      "wrong constituent mint",
    );
    await expectFailure(
      program.methods
        .mintInKind(new BN(1))
        .accounts(userAccounts(state.user, { indexMint: wrongIndex, userIndex: wrongIndexAccount }))
        .signers([state.user.keypair])
        .rpc(),
      "wrong INDEX mint",
    );
    await expectFailure(
      program.methods
        .mintInKind(new BN(1))
        .accounts(userAccounts(state.user, { userHail: state.user.https }))
        .signers([state.user.keypair])
        .rpc(),
      "wrong user token account",
    );
    await expectFailure(
      program.methods
        .mintInKind(new BN(1))
        .accounts(userAccounts(state.user, { vaultHttps: vaultJitosol }))
        .signers([state.user.keypair])
        .rpc(),
      "aliased mutable vault accounts",
    );
  });

  it("S-03/S-20 failed backing transfer rolls back earlier transfers and mints nothing", async function () {
    const before = {
      jito: await amount(state.poor.jitosol),
      https: await amount(state.poor.https),
      vaultJito: await amount(vaultJitosol),
      vaultHttps: await amount(vaultHttps),
      supply: await supply(),
    };
    await expectFailure(
      program.methods
        .mintInKind(new BN(1000))
        .accounts(userAccounts(state.poor))
        .signers([state.poor.keypair])
        .rpc(),
      "missing HAIL backing",
    );
    expect(await amount(state.poor.jitosol)).to.equal(before.jito);
    expect(await amount(state.poor.https)).to.equal(before.https);
    expect(await amount(vaultJitosol)).to.equal(before.vaultJito);
    expect(await amount(vaultHttps)).to.equal(before.vaultHttps);
    expect(await supply()).to.equal(before.supply);
  });

  it("S-11 exact proportional mint transfers backing first and preserves claims", async function () {
    const preBalances = [await amount(vaultJitosol), await amount(vaultHttps), await amount(vaultHail)];
    const preSupply = await supply();
    const signature = await program.methods
      .mintInKind(new BN(1000))
      .accounts(userAccounts())
      .signers([state.user.keypair])
      .rpc();
    const postBalances = [await amount(vaultJitosol), await amount(vaultHttps), await amount(vaultHail)];
    const postSupply = await supply();
    expect(postBalances.map((value, i) => value - preBalances[i])).to.deep.equal([500n, 250n, 200n]);
    expect(postSupply - preSupply).to.equal(1000n);
    for (let i = 0; i < 3; i += 1) {
      expect(postBalances[i] * preSupply >= preBalances[i] * postSupply).to.equal(true);
    }
    const event = await parseEvent(signature, "indexMinted");
    expect(event.data.indexAmount.toString()).to.equal("1000");
    expect(event.data.jitosolAmount.toString()).to.equal("500");
  });

  it("S-11 ceiling mint and S-12 floor redemption use correct non-divisible math", async function () {
    const mintQ = 7n;
    const beforeMint = [await amount(vaultJitosol), await amount(vaultHttps), await amount(vaultHail)];
    const supplyBeforeMint = await supply();
    const required = beforeMint.map((balance) => ceilDiv(mintQ * balance, supplyBeforeMint));
    await program.methods
      .mintInKind(new BN(mintQ.toString()))
      .accounts(userAccounts())
      .signers([state.user.keypair])
      .rpc();
    const afterMint = [await amount(vaultJitosol), await amount(vaultHttps), await amount(vaultHail)];
    expect(afterMint.map((value, i) => value - beforeMint[i])).to.deep.equal(required);

    const redeemQ = 7n;
    const supplyBeforeRedeem = await supply();
    const expectedOut = afterMint.map((balance) => (redeemQ * balance) / supplyBeforeRedeem);
    const userBefore = [await amount(state.user.jitosol), await amount(state.user.https), await amount(state.user.hail)];
    const signature = await program.methods
      .redeemInKind(new BN(redeemQ.toString()))
      .accounts(userAccounts())
      .signers([state.user.keypair])
      .rpc();
    const userAfter = [await amount(state.user.jitosol), await amount(state.user.https), await amount(state.user.hail)];
    expect(userAfter.map((value, i) => value - userBefore[i])).to.deep.equal(expectedOut);
    const event = await parseEvent(signature, "indexRedeemed");
    expect(event.data.jitosolAmount.toString()).to.equal(expectedOut[0].toString());
    expect(event.data.httpsAmount.toString()).to.equal(expectedOut[1].toString());
    expect(event.data.hailAmount.toString()).to.equal(expectedOut[2].toString());
  });

  it("S-13/S-21/S-22/S-23 zero and tiny requests fail without rounding extraction", async function () {
    for (const method of [
      () => program.methods.mintInKind(new BN(0)),
      () => program.methods.redeemInKind(new BN(0)),
      () => program.methods.redeemInKind(new BN(1)),
    ]) {
      await expectFailure(
        method().accounts(userAccounts()).signers([state.user.keypair]).rpc(),
        "zero/tiny request",
      );
    }

    const before = [await amount(state.user.jitosol), await amount(state.user.https), await amount(state.user.hail)];
    const supplyBefore = await supply();
    await program.methods
      .mintInKind(new BN(8))
      .accounts(userAccounts())
      .signers([state.user.keypair])
      .rpc();
    await program.methods
      .redeemInKind(new BN(8))
      .accounts(userAccounts())
      .signers([state.user.keypair])
      .rpc();
    const after = [await amount(state.user.jitosol), await amount(state.user.https), await amount(state.user.hail)];
    after.forEach((value, i) => expect(value <= before[i]).to.equal(true));
    expect(await supply()).to.equal(supplyBefore);
  });

  it("S-14 a u64-max mint fails safely with no wrap or state change", async function () {
    const before = [await amount(vaultJitosol), await amount(vaultHttps), await amount(vaultHail), await supply()];
    await expectFailure(
      program.methods
        .mintInKind(new BN("18446744073709551615"))
        .accounts(userAccounts())
        .signers([state.user.keypair])
        .rpc(),
      "u64-max mint",
    );
    expect([await amount(vaultJitosol), await amount(vaultHttps), await amount(vaultHail), await supply()]).to.deep.equal(before);
  });

  it("S-15/S-16 mint pause blocks minting but leaves ordinary redemption available", async function () {
    await program.methods
      .setMintPaused(true)
      .accounts({ admin: payer.publicKey, config, indexMint })
      .rpc();
    await expectFailure(
      program.methods
        .mintInKind(new BN(10))
        .accounts(userAccounts())
        .signers([state.user.keypair])
        .rpc(),
      "paused mint",
    );
    const supplyBefore = await supply();
    await program.methods
      .redeemInKind(new BN(10))
      .accounts(userAccounts())
      .signers([state.user.keypair])
      .rpc();
    expect(await supply()).to.equal(supplyBefore - 10n);
    await program.methods
      .setMintPaused(false)
      .accounts({ admin: payer.publicKey, config, indexMint })
      .rpc();
  });

  it("S-17/S-18 direct donations become backing, distort requirements, and cannot be stolen", async function () {
    await transfer(connection, state.attacker.keypair, state.attacker.jitosol, vaultJitosol, state.attacker.keypair, 10_000n);
    await transfer(connection, state.attacker.keypair, state.attacker.https, vaultHttps, state.attacker.keypair, 11n);
    await transfer(connection, state.attacker.keypair, state.attacker.hail, vaultHail, state.attacker.keypair, 13n);

    const balances = [await amount(vaultJitosol), await amount(vaultHttps), await amount(vaultHail)];
    const currentSupply = await supply();
    const q = 20n;
    const expected = balances.map((balance) => ceilDiv(q * balance, currentSupply));
    const userBefore = [await amount(state.user.jitosol), await amount(state.user.https), await amount(state.user.hail)];
    await program.methods
      .mintInKind(new BN(q.toString()))
      .accounts(userAccounts())
      .signers([state.user.keypair])
      .rpc();
    const userAfter = [await amount(state.user.jitosol), await amount(state.user.https), await amount(state.user.hail)];
    expect(userBefore.map((value, i) => value - userAfter[i])).to.deep.equal(expected);
    expect(expected[0] > expected[1] && expected[0] > expected[2]).to.equal(true);
  });

  it("S-02/S-25 exposes no withdrawal or config mutation path", async function () {
    const instructionNames = program.idl.instructions.map((instruction) => instruction.name).sort();
    expect(instructionNames).to.deep.equal([
      "finalizeGenesis",
      "genesisDeposit",
      "initializeIndex",
      "mintInKind",
      "redeemInKind",
      "setMintPaused",
    ]);
    expect(instructionNames.some((name) => name.includes("withdraw"))).to.equal(false);
    const account = await program.account.indexConfig.fetch(config);
    expect(account.jitosolMint.equals(state.jitosolMint)).to.equal(true);
    expect(account.httpsMint.equals(state.httpsMint)).to.equal(true);
    expect(account.hailMint.equals(state.hailMint)).to.equal(true);
  });

  it("S-10 full-supply redemption returns every donated vault unit and burns supply to zero", async function () {
    const userIndex = await amount(state.user.index);
    if (userIndex > 0n) {
      await transfer(connection, state.user.keypair, state.user.index, state.adminIndex, state.user.keypair, userIndex);
    }
    const totalSupply = await supply();
    expect(await amount(state.adminIndex)).to.equal(totalSupply);
    const vaultBefore = [await amount(vaultJitosol), await amount(vaultHttps), await amount(vaultHail)];
    const adminBefore = [await amount(state.adminJitosol), await amount(state.adminHttps), await amount(state.adminHail)];
    await program.methods
      .redeemInKind(new BN(totalSupply.toString()))
      .accounts({
        ...userAccounts({
          keypair: payer,
          index: state.adminIndex,
          jitosol: state.adminJitosol,
          https: state.adminHttps,
          hail: state.adminHail,
        }),
        user: payer.publicKey,
      })
      .rpc();
    expect(await supply()).to.equal(0n);
    expect([await amount(vaultJitosol), await amount(vaultHttps), await amount(vaultHail)]).to.deep.equal([0n, 0n, 0n]);
    expect([
      (await amount(state.adminJitosol)) - adminBefore[0],
      (await amount(state.adminHttps)) - adminBefore[1],
      (await amount(state.adminHail)) - adminBefore[2],
    ]).to.deep.equal(vaultBefore);
  });
});
