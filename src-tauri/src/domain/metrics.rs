use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
#[allow(dead_code)]
pub enum MetricStatus {
    Available,
    Unavailable,
    Unsupported,
    Stale,
    Error,
}

#[derive(Debug, Clone, Serialize)]
pub struct MetricValue {
    pub value: Option<f64>,
    pub unit: &'static str,
    pub status: MetricStatus,
}

impl MetricValue {
    pub fn available(value: f64, unit: &'static str) -> Self {
        Self {
            value: Some(value),
            unit,
            status: MetricStatus::Available,
        }
    }

    pub fn unavailable(unit: &'static str) -> Self {
        Self {
            value: None,
            unit,
            status: MetricStatus::Unavailable,
        }
    }

    pub fn unsupported(unit: &'static str) -> Self {
        Self {
            value: None,
            unit,
            status: MetricStatus::Unsupported,
        }
    }

    pub fn error(unit: &'static str) -> Self {
        Self {
            value: None,
            unit,
            status: MetricStatus::Error,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemSnapshot {
    pub schema_version: u8,
    pub observed_at: String,
    pub cpu_usage_percent: MetricValue,
    pub cpu_sample_interval_ms: Option<u64>,
    pub memory_total_bytes: u64,
    pub memory_used_bytes: u64,
    pub memory_usage_percent: MetricValue,
    pub process_count: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metric_value_preserves_unit_and_status() {
        let metric = MetricValue::available(42.0, "%");
        assert_eq!(metric.value, Some(42.0));
        assert_eq!(metric.unit, "%");
        assert!(matches!(metric.status, MetricStatus::Available));
    }
}
