use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};

use crate::{
    PolledSource, Source,
    blocking_background_work::PreparedOnce,
    network_connectivity::icmp_echo_probes::{
        LatencyProbeError, PROBE_POLLING, ProbeWindow, echo_round_trip,
    },
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InternetLatency {
    pub window: ProbeWindow,
}

#[derive(Debug, Clone, Hash)]
pub struct InternetLatencySource {
    pub internet_host: IpAddr,
}

impl Source for InternetLatencySource {
    type Value = InternetLatency;
    type SourceError = LatencyProbeError;

    const NAME: &'static str = "Internet latency";
}

#[derive(Default)]
pub struct LatencyProbe {
    echo_sequence: u16,
    window: PreparedOnce<ProbeWindow>,
}

impl PolledSource for InternetLatencySource {
    const POLL_PERIOD: Duration = PROBE_POLLING;

    type PollState = LatencyProbe;

    #[expect(
        clippy::disallowed_methods,
        reason = "icmp echo sequence numbers wrap around by design"
    )]
    async fn poll(&self, probe: &mut LatencyProbe) -> Result<InternetLatency, Self::SourceError> {
        let internet_host = &self.internet_host;
        let sequence = probe.echo_sequence;
        probe.echo_sequence = probe.echo_sequence.wrapping_add(1);
        let outcome = echo_round_trip(SocketAddr::new(*internet_host, 0), sequence).await?;
        let window = probe
            .window
            .prepared_with(|| ProbeWindow::empty(*internet_host));
        *window = window.clone().recorded(outcome);
        Ok(InternetLatency {
            window: window.clone(),
        })
    }
}
