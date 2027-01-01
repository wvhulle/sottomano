use std::time::{Duration, Instant};

use uom::si::frequency::hertz;

use super::{
    LlamaServer, LlamaSlot, SampledTokenRate, SlotAssignment, SlotWork,
    llama_server_listings::ListedSlot,
};
use crate::ai_usage_spend::token_quantities::TokenCount;

fn listed_slots(slots_json: &str) -> Vec<LlamaSlot> {
    serde_json::from_str::<Vec<ListedSlot>>(slots_json)
        .expect("the slot listing parses")
        .into_iter()
        .map(LlamaSlot::from)
        .collect()
}

fn sampled_server(slots_json: &str, sampled_at: Instant) -> LlamaServer {
    LlamaServer {
        models: Vec::new(),
        slots: listed_slots(slots_json),
        generation_rate: SampledTokenRate::Unmeasured,
        prompt_processing_rate: SampledTokenRate::Unmeasured,
        sampled_at,
    }
}

fn measured_hertz(rate: SampledTokenRate) -> f64 {
    match rate {
        SampledTokenRate::Measured(rate) => rate.token_frequency.get::<hertz>(),
        SampledTokenRate::Unmeasured => panic!("the rate was not measured"),
    }
}

#[test]
fn slot_listing_with_never_used_slot_parses() {
    let slots = listed_slots(
        r#"[
  {"id":2,"n_ctx":32768,"is_processing":true,"id_task":594,"n_prompt_tokens":303,
   "n_prompt_tokens_processed":4,"n_prompt_tokens_cache":298,
   "next_token":[{"has_next_token":true,"has_new_line":false,"n_remain":2,"n_decoded":1}]},
  {"id":3,"n_ctx":32768,"is_processing":false,"id_task":null,"n_prompt_tokens":null,
   "n_prompt_tokens_processed":null,"n_prompt_tokens_cache":null,"next_token":null}
]"#,
    );

    assert_eq!(slots.len(), 2);
    assert_eq!(slots[0].work, SlotWork::Processing);
    let SlotAssignment::Assigned(busy_task) = slots[0].task else {
        panic!("the processing slot has a task");
    };
    assert_eq!(busy_task.prompt_tokens, TokenCount { token_total: 303 });
    assert_eq!(
        busy_task.processed_prompt_tokens,
        TokenCount { token_total: 4 }
    );
    assert_eq!(busy_task.decoded_tokens, TokenCount { token_total: 1 });
    assert_eq!(slots[1].work, SlotWork::Idle);
    assert_eq!(slots[1].task, SlotAssignment::Unassigned);
}

#[test]
fn prompt_ingestion_is_rated_apart_from_decoding() {
    let first_sample_instant = Instant::now();
    let earlier = sampled_server(
        r#"[{"id":1,"n_ctx":32768,"is_processing":true,"id_task":14,"n_prompt_tokens":15864,
            "n_prompt_tokens_processed":2048,"next_token":[{"n_decoded":0}]}]"#,
        first_sample_instant,
    );
    let later = sampled_server(
        r#"[{"id":1,"n_ctx":32768,"is_processing":true,"id_task":14,"n_prompt_tokens":15864,
            "n_prompt_tokens_processed":4096,"next_token":[{"n_decoded":0}]}]"#,
        first_sample_instant + Duration::from_secs(2),
    );

    let rated = later.rated_since(&earlier);

    assert!((measured_hertz(rated.prompt_processing_rate) - 1024.0).abs() < 1e-6);
    assert!(measured_hertz(rated.generation_rate).abs() < 1e-6);
}
