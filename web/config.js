// Network config. CANONICAL is filled in after the reference deployment.
window.CR_CONFIG = {
  rpcUrl: "https://soroban-testnet.stellar.org",
  passphrase: "Test SDF Network ; September 2015",
  friendbotUrl: "https://friendbot.stellar.org",
  explorer: "https://stellar.expert/explorer/testnet",
  sdkUrl: "https://cdn.jsdelivr.net/npm/@stellar/stellar-sdk@17.5.0/dist/stellar-sdk.min.js",
  CANONICAL: {
    "contractId": "CCASU6RTQUVJWFWGUZ5RUMPWSWZ75PZXD2VOQFH3MERENY447ZQPNGQK",
    "wasmHash": "2e8f3213b4c0342db7e0e0003479baef85f93672f3636362dd2b00dcef70316e",
    "admin": "GCSS7GZHAX2ZFTHBXNCOPMWESDVJKTAHQIFUCTQNXS324XMSJDMJ2F6R",
    "facility": "GCTGLQ3LPX26FZ6T3V4XX4UJUHZASRXUENX7LVMLPMGE2ZWV3SSZ35TF",
    "txs": {
      "upload_wasm": "6e6c7c0e8dead716e4298f8640e75fbe6b66ea381c9de0a43346b4b58d8d0991",
      "deploy": "35a115bf12090b955538e32118004443796ba1dd5278608d2a72d878a4d7f0e3",
      "init": "eb5f5b7f4e2eb342e96a0ec87086a4e56bb48e5dff1cbc0be829f1912bfd9028",
      "register_facility": "2b2fef2c68c98055c8039c2f11524af09c09368168e607f87214524dde623572",
      "enroll_resident": "7d5e67311021eb6436011f843ae37f6825040653006ed7a8ba1696207998f076",
      "approve_sender": "df11b45c904b9d150ce9ee6a74e5db6355ad86f3c3f24d71784320b5e92727b8",
      "deposit_1": "60e7fdcbbac811fc6f71766c6b1a78638389aafbe4f51af1b76cc8033d161ce0",
      "credit_1": "acbdee26974c8ae9a77180d3d14b8503e356e3e3cf0a76f7e4fce7d4f055d6d2",
      "deposit_2": "2bded99b2c9bf1fcee9b4c858cb994f22bb671549ff6b9c68287410c2f0027e2",
      "reject_2": "d3825a28fd3a1046d66eaea149d1eb44e3abb1b3ce5d43a7865ff52d31ab3994",
      "deposit_3": "c1bf024d72271efa6df233b7d120f6fe4f67f746d6b6ec2eba89935fd2355e18"
    }
  },
};
