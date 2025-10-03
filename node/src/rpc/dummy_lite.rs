//! Dummy lite RPC endpoint to exercise transaction status transitions.

use std::sync::Arc;

use codec::Encode;
use futures::StreamExt;
use jsonrpsee::{core::async_trait, proc_macros::rpc, types::ErrorObjectOwned};
use sc_transaction_pool_api::{TransactionPool, TransactionSource, TransactionStatus};
use serde::Serialize;
use serde_json::Value;
use solochain_template_runtime::{
    opaque::Block,
    AccountId,
    Runtime,
    RuntimeCall,
    Signature,
    SignedPayload,
    TxExtension,
    UncheckedExtrinsic,
};
use sp_api::ProvideRuntimeApi;
use sp_blockchain::{Error as BlockChainError, HeaderBackend, HeaderMetadata};
use sp_core::{sr25519, Pair, H256};
use sp_runtime::{
    generic::Era,
    traits::{BlakeTwo256, Hash, NumberFor, SaturatedConversion},
    MultiAddress,
    OpaqueExtrinsic,
};
use substrate_frame_rpc_system::AccountNonceApi;
use tokio::time::{timeout, Duration, Instant};

/// JSON payload returned by the dummy lite RPC.
#[derive(Debug, Serialize, Clone)]
pub struct DummyUpsertResponse {
    /// Synthetic CID returned to the caller.
    pub user_profile_cid_new: String,
    /// Minimal transaction summary.
    pub upsert_tx: DummyOnchainTx,
}

/// Transaction metadata returned to the caller.
#[derive(Debug, Serialize, Clone)]
pub struct DummyOnchainTx {
    /// Transaction hash (hex encoded).
    pub tx_hash: String,
    /// Block hash where the transaction was first observed in block.
    pub in_block: Option<String>,
    /// Block hash that finalized the transaction (may match `in_block`).
    pub finalized: Option<String>,
}

/// Minimal RPC implementation that bridges the CLI command with a dummy extrinsic.
pub struct LiteUpsertRpc<C, P> {
    client: Arc<C>,
    pool: Arc<P>,
}

impl<C, P> LiteUpsertRpc<C, P> {
    /// Construct a new RPC helper.
    pub fn new(client: Arc<C>, pool: Arc<P>) -> Self {
        Self { client, pool }
    }

    fn dummy_cid(&self, user_address: &str) -> String {
        let trimmed = user_address.trim().trim_start_matches("0x");
        format!("dummy-cid-{}", trimmed.to_lowercase())
    }

    fn build_remark(&self, user_address: &str, request: &Value) -> Vec<u8> {
        let mut remark = format!("dummy-lite:{}:", user_address.to_lowercase());
        if let Ok(snippet) = serde_json::to_string(request) {
            let preview: String = snippet.chars().take(48).collect();
            remark.push_str(&preview);
        }
        remark.into_bytes()
    }

    fn build_extrinsic(
        &self,
        best_hash: <Block as sp_runtime::traits::Block>::Hash,
        best_number: NumberFor<Block>,
        genesis_hash: <Block as sp_runtime::traits::Block>::Hash,
        remark: Vec<u8>,
    ) -> Result<OpaqueExtrinsic, ErrorObjectOwned>
    where
        C: ProvideRuntimeApi<Block>,
        C::Api: AccountNonceApi<Block, AccountId, solochain_template_runtime::Nonce>,
    {
        let signer = sr25519::Pair::from_string("//Alice", None)
            .map_err(|e| rpc_error(format!("Failed to initialize dev signer: {e}")))?;
        let account_id: AccountId = signer.public().into();
        let nonce = self
            .client
            .runtime_api()
            .account_nonce(best_hash, account_id.clone())
            .map_err(|e| rpc_error(format!("Failed to fetch account nonce: {e}")))?;

        let call = RuntimeCall::System(frame_system::Call::remark { remark });
        let tx_ext = self.transaction_extension(best_number, nonce);
        let raw_payload = SignedPayload::from_raw(
            call.clone(),
            tx_ext.clone(),
            self.transaction_implicit(genesis_hash, best_hash),
        );
        let signature: Signature = raw_payload
            .using_encoded(|payload| signer.sign(payload))
            .into();

        let unchecked = UncheckedExtrinsic::new_signed(
            call,
            MultiAddress::Id(account_id),
            signature,
            tx_ext,
        );

        Ok(unchecked.into())
    }

    fn transaction_extension(
        &self,
        best_number: NumberFor<Block>,
        nonce: solochain_template_runtime::Nonce,
    ) -> TxExtension {
        let period: u64 = 64;
        (
            frame_system::CheckNonZeroSender::<Runtime>::new(),
            frame_system::CheckSpecVersion::<Runtime>::new(),
            frame_system::CheckTxVersion::<Runtime>::new(),
            frame_system::CheckGenesis::<Runtime>::new(),
            frame_system::CheckEra::<Runtime>::from(Era::mortal(
                period,
                best_number.saturated_into(),
            )),
            frame_system::CheckNonce::<Runtime>::from(nonce),
            frame_system::CheckWeight::<Runtime>::new(),
            pallet_transaction_payment::ChargeTransactionPayment::<Runtime>::from(0),
            frame_metadata_hash_extension::CheckMetadataHash::<Runtime>::new(false),
            frame_system::WeightReclaim::<Runtime>::new(),
        )
    }

    fn transaction_implicit(
        &self,
        genesis_hash: <Block as sp_runtime::traits::Block>::Hash,
        best_hash: <Block as sp_runtime::traits::Block>::Hash,
    ) -> <TxExtension as sp_runtime::traits::TransactionExtension<RuntimeCall>>::Implicit {
        (
            (),
            solochain_template_runtime::VERSION.spec_version,
            solochain_template_runtime::VERSION.transaction_version,
            genesis_hash,
            best_hash,
            (),
            (),
            (),
            None::<[u8; 32]>,
            (),
        )
    }
}

fn rpc_error(message: impl Into<String>) -> ErrorObjectOwned {
    ErrorObjectOwned::owned(-32000, message.into(), None::<()>)
}

#[rpc(server)]
pub trait DummyLiteRpc {
    /// Submit a dummy transaction and wait for block inclusion/finalization.
    #[method(name = "userStorage_upsertUserData_lite")]
    async fn upsert_user_data_lite(
        &self,
        user_address: String,
        decrypted_upsert_request: Value,
    ) -> Result<DummyUpsertResponse, ErrorObjectOwned>;
}

#[async_trait]
impl<C, P> DummyLiteRpcServer for LiteUpsertRpc<C, P>
where
    C: ProvideRuntimeApi<Block>
        + HeaderBackend<Block>
        + HeaderMetadata<Block, Error = BlockChainError>
        + Send
        + Sync
        + 'static,
    C::Api: AccountNonceApi<Block, AccountId, solochain_template_runtime::Nonce>,
    P: TransactionPool<Block = Block> + 'static,
{
    async fn upsert_user_data_lite(
        &self,
        user_address: String,
        decrypted_upsert_request: Value,
    ) -> Result<DummyUpsertResponse, ErrorObjectOwned> {
        let chain_info = self.client.info();
        let remark = self.build_remark(&user_address, &decrypted_upsert_request);
        let extrinsic = self
            .build_extrinsic(
                chain_info.best_hash,
                chain_info.best_number,
                chain_info.genesis_hash,
                remark,
            )?;

        let tx_hash = BlakeTwo256::hash_of(&extrinsic);
        let mut status_stream = self
            .pool
            .submit_and_watch(chain_info.best_hash, TransactionSource::External, extrinsic)
            .await
            .map_err(|e| rpc_error(format!("Failed to submit extrinsic: {e}")))?;

        let mut in_block: Option<H256> = None;
        let mut finalized: Option<H256> = None;
        let deadline = Instant::now() + Duration::from_secs(12);

        loop {
            let now = Instant::now();
            if now >= deadline {
                break;
            }

            let remaining = deadline.saturating_duration_since(now);
            match timeout(remaining, status_stream.next()).await {
                Ok(Some(status)) => match status {
                    TransactionStatus::InBlock((block_hash, _)) => in_block = Some(block_hash),
                    TransactionStatus::Finalized((block_hash, _)) => {
                        finalized = Some(block_hash);
                        break;
                    }
                    TransactionStatus::FinalityTimeout(block_hash) => {
                        finalized = Some(block_hash);
                        break;
                    }
                    TransactionStatus::Invalid => {
                        return Err(rpc_error("Dummy extrinsic was rejected as invalid"));
                    }
                    TransactionStatus::Dropped => {
                        return Err(rpc_error("Dummy extrinsic was dropped by the pool"));
                    }
                    TransactionStatus::Usurped(_) => {
                        return Err(rpc_error("Dummy extrinsic was usurped"));
                    }
                    _ => {}
                },
                Ok(None) => break,
                Err(_) => break,
            }
        }

        let response = DummyUpsertResponse {
            user_profile_cid_new: self.dummy_cid(&user_address),
            upsert_tx: DummyOnchainTx {
                tx_hash: format!("{:#x}", tx_hash),
                in_block: in_block.map(|hash| format!("{:#x}", hash)),
                finalized: finalized.or(in_block).map(|hash| format!("{:#x}", hash)),
            },
        };

        Ok(response)
    }
}
