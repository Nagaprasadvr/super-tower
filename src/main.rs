use std::{
    net::{Ipv4Addr, SocketAddr},
    str::FromStr,
};

use anyhow::Context;
use borsh::{BorshDeserialize, BorshSerialize};
use num_derive::FromPrimitive;
use super_quinn::{
    config::SuperQuinnConfig,
    error::{SuperQuinnError, SuperQuinnResult},
    message::{Message, MessageSender},
    network::QuicClient,
};

use crate::checker::check_rpc;

mod checker;

#[derive(Debug, BorshSerialize, BorshDeserialize)]
pub struct TowerBuffer {
    pub buffer: Vec<u8>,
}
#[derive(Debug, BorshSerialize, BorshDeserialize)]
pub struct SendSignal;

#[repr(u16)]
#[derive(Debug, FromPrimitive)]
pub enum MyMessageType {
    TowerBuffer,
    SendSignal,
}

impl Message for TowerBuffer {
    const MSG_TYPE_DISCRIMINATOR: u16 = 0;

    fn message_len(&self) -> u16 {
        (size_of::<usize>() + 1 + self.buffer.len()) as u16
    }

    fn pack(&self) -> SuperQuinnResult<Vec<u8>> {
        borsh::to_vec(self).map_err(|_e| SuperQuinnError::InvalidMessage)
    }

    fn unpack(bytes: &[u8]) -> SuperQuinnResult<Self> {
        borsh::from_slice(bytes).map_err(|_e| SuperQuinnError::InvalidMessage)
    }
}

impl Message for SendSignal {
    const MSG_TYPE_DISCRIMINATOR: u16 = 1;

    fn message_len(&self) -> u16 {
        0
    }

    fn pack(&self) -> SuperQuinnResult<Vec<u8>> {
        borsh::to_vec(self).map_err(|_e| SuperQuinnError::InvalidMessage)
    }

    fn unpack(bytes: &[u8]) -> SuperQuinnResult<Self> {
        borsh::from_slice(bytes).map_err(|_e| SuperQuinnError::InvalidMessage)
    }
}

#[tokio::main(flavor = "multi_thread")]
async fn main() -> anyhow::Result<()> {
    dotenv::dotenv().ok();

    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .init();

    let config = SuperQuinnConfig::parse();

    let (client, tx) = QuicClient::spawn(&config);

    let msg_sender = MessageSender::new(tx);

    let primary_node_addr = SocketAddr::from_str("127.0.0.1:4000").context("socket addr error")?;

    check_rpc(msg_sender, primary_node_addr).await?;

    client.await??;

    Ok(())
}
