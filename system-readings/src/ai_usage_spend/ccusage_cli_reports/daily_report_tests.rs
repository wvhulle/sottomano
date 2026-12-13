use chrono::NaiveDate;

use crate::ai_usage_spend::{
    calendar_spend_forecast::CalendarSpan, ccusage_cli_reports::DailyReport,
    token_quantities::TokenCount,
};

#[test]
fn daily_report_keeps_token_breakdown_and_model_tokens() {
    let report_json = r#"{
  "daily": [
    {
      "cacheCreationTokens": 477493,
      "cacheReadTokens": 7110228,
      "date": "2026-12-13",
      "inputTokens": 89,
      "modelBreakdowns": [
        {
          "cacheCreationTokens": 477493,
          "cacheReadTokens": 7110228,
          "cost": 5.8840656,
          "inputTokens": 89,
          "modelName": "claude-opus-5-5",
          "outputTokens": 32086
        }
      ],
      "modelsUsed": ["claude-opus-5-5"],
      "outputTokens": 32086,
      "totalCost": 5.8840656,
      "totalTokens": 7619896
    }
  ]
}"#;
    let report: DailyReport = serde_json::from_str(report_json).unwrap();
    let day = NaiveDate::from_ymd_opt(2026, 12, 13).unwrap();
    let usage = report.period(CalendarSpan::day(day)).usage;
    assert_eq!(
        usage.tokens.total_tokens(),
        TokenCount {
            token_total: 7_619_896
        }
    );
    assert_eq!(
        usage.tokens.output_tokens,
        TokenCount {
            token_total: 32_086
        }
    );
    let [model_spend] = usage.models.model_spends.as_slice() else {
        panic!("one model expected");
    };
    assert_eq!(
        model_spend.tokens,
        TokenCount {
            token_total: 7_619_896
        }
    );
}
