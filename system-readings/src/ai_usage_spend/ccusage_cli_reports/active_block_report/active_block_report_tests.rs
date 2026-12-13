use uom::si::frequency::hertz;

use crate::ai_usage_spend::{
    ccusage_cli_reports::active_block_report::{BlockProjection, decoded_blocks},
    token_quantities::TokenCount,
};

#[test]
fn active_block_reports_tokens_and_indicator_rate() {
    let report_json = r#"{
  "blocks": [
    {
      "actualEndTime": "2026-12-13T08:23:06.610Z",
      "burnRate": {
        "costPerHour": 43.006385003865084,
        "tokensPerMinute": 915347.9502726067,
        "tokensPerMinuteForIndicator": 3920.122862667342
      },
      "costUSD": 5.826158599999999,
      "endTime": "2026-12-13T13:00:00.000Z",
      "entries": 43,
      "id": "2026-12-13T08:00:00.000Z",
      "isActive": true,
      "isGap": false,
      "models": ["claude-opus-5-5"],
      "projection": {
        "remainingMinutes": 277,
        "totalCost": 204.37,
        "totalTokens": 260991620
      },
      "startTime": "2026-12-13T08:00:00.000Z",
      "tokenCounts": {
        "cacheCreationInputTokens": 475461,
        "cacheReadInputTokens": 6932913,
        "inputTokens": 87,
        "outputTokens": 31777
      },
      "totalTokens": 7440238
    }
  ]
}"#;
    let blocks = decoded_blocks(report_json).unwrap();
    let [block] = blocks.as_slice() else {
        panic!("one active block expected, got {}", blocks.len());
    };
    assert_eq!(
        block.tokens.total_tokens(),
        TokenCount {
            token_total: 7_440_238
        }
    );
    assert_eq!(
        block.tokens.cache_write_tokens,
        TokenCount {
            token_total: 475_461
        }
    );
    let BlockProjection::Projected {
        token_rate,
        projected_tokens,
        ..
    } = block.projection
    else {
        panic!("the block carries a burn rate and projection");
    };
    assert!((token_rate.token_frequency.get::<hertz>() - 65.335_381).abs() < 1e-3);
    assert_eq!(
        projected_tokens,
        TokenCount {
            token_total: 260_991_620
        }
    );
}
