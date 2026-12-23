//! `maul chat`: sends one message to the paired hub and streams the
//! reply to stdout, per `GATES.md`'s G2.2 "on one machine ... `maul chat`
//! works end to end" acceptance text.

use std::io::{BufRead, Write};

use maul_proto::{Infer, Privacy, Step, StepKind, V1};
use uuid::Uuid;

use maul_client::remote::Session;

use crate::store::Store;

pub async fn cmd_chat(store: &Store, message: Option<String>) -> anyhow::Result<()> {
    let identity = store.load_identity()?;
    let hub = store.load_hub()?;

    let message = match message {
        Some(message) => message,
        None => {
            print!("> ");
            std::io::stdout().flush()?;
            let mut line = String::new();
            std::io::stdin().lock().read_line(&mut line)?;
            line.trim().to_string()
        }
    };

    let session = Session::connect(&identity, &hub).await?;
    let request_id = Uuid::now_v7();
    let mut reply = session
        .infer(Infer {
            v: V1,
            request_id,
            step: Step {
                kind: StepKind::Other,
                est_prompt_tokens: (message.len() as u32 / 4).max(1),
                max_output_tokens: 512,
                needs: None,
                data_locality: None,
                privacy: Privacy::DevicesOnly,
                latency_budget_ms: 30_000,
                trace_id: request_id.to_string(),
            },
            model: "auto".to_string(),
            body: serde_json::json!({
                "messages": [{"role": "user", "content": message}],
            }),
            deadline_ms: None,
        })
        .await?;

    while let Some(delta) = reply.next().await? {
        if let Some(content) = delta.content {
            print!("{content}");
            std::io::stdout().flush()?;
        }
    }
    println!();
    Ok(())
}
