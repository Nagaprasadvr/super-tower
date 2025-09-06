use anyhow::anyhow;
use once_cell::sync::Lazy;
use solana_commitment_config::CommitmentConfig;
use solana_rpc_client::nonblocking::rpc_client::RpcClient;
use solana_signer::Signer;
use std::{env, net::SocketAddr, time::Duration};
use super_quinn::{
    config::SuperQuinnConfig,
    message::{Message, MessageSender, RawMessage, RawMsgsWithAddr},
};
use tokio::{sync::watch, time::sleep};

use crate::SendSignal;

pub static SWITCH_CHANNEL: Lazy<watch::Sender<bool>> = Lazy::new(|| {
    let (tx, _) = watch::channel(false);

    tx
});

pub fn request_switch() {
    let _ = SWITCH_CHANNEL.send(true);
}
pub fn switch_complete() {
    let _ = SWITCH_CHANNEL.send(false);
}

pub fn should_switch() -> bool {
    *SWITCH_CHANNEL.borrow()
}

pub async fn check_rpc(
    msg_sender: MessageSender,
    primary_node_address: SocketAddr,
) -> Result<(), anyhow::Error> {
    let node_url =
        std::env::var("BACKUP_NODE_RPC").unwrap_or_else(|_| "http://localhost:8899".to_string());
    let rpc_url =
        std::env::var("MAIN_RPC_URL").unwrap_or_else(|_| "http://localhost:8899".to_string());

    let node_client = RpcClient::new(node_url); // This node need to be other node ( not the one server is running on )
    let rpc_client = RpcClient::new(rpc_url);
    let mut retry_count: u64 = 0;
    let max_retry_count = 5;
    let mut get_slot_while_retrying = async |client: &RpcClient| {
        loop {
            match client
                .get_slot_with_commitment(CommitmentConfig::confirmed())
                .await
            {
                Ok(r) => {
                    retry_count = 0;
                    return Ok(r);
                }
                Err(e) => {
                    if retry_count >= max_retry_count {
                        return Err(e);
                    }
                    retry_count = retry_count.saturating_add(1);

                    sleep(Duration::from_millis(100)).await;
                }
            };
        }
    };

    loop {
        let node_slot = get_slot_while_retrying(&node_client).await?;
        let rpc_slot = get_slot_while_retrying(&rpc_client).await?;
        let slot_distance = rpc_slot.saturating_sub(node_slot);
        let max_catchup_slot = env::var("MAX_CATCHUP_SLOT")
            .expect("Error: unable to read max catchup slot")
            .parse::<u64>()
            .expect("Error: unable to parse max catchup slot");

        if slot_distance > max_catchup_slot {
            let packed_signal = SendSignal {}.pack();
            if let Ok(signal) = packed_signal {
                msg_sender
                    .send_msgs(vec![RawMsgsWithAddr(
                        vec![RawMessage::new(0, signal)],
                        primary_node_address,
                    )])
                    .await
                    .map_err(|e| anyhow!("msg send errr {:?}", e.to_string()))?;
                break;
            }
        }
    }
    Ok(())
}

pub fn check_keys() -> Result<bool, anyhow::Error> {
    let ref_key_path = env::var("PATH_REF_ID")?;
    let primary_key_path = env::var("PATH_MAIN_ID")?;

    let ref_keypair =
        solana_keypair::read_keypair_file(ref_key_path).expect("Error: unable to read ref keypair");
    let primary_keypair = solana_keypair::read_keypair_file(primary_key_path)
        .expect("Error: unable to read primary keypair");

    if ref_keypair.pubkey() == primary_keypair.pubkey() {
        Ok(true)
    } else {
        Ok(false)
    }
}
