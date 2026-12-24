use std::{fmt, num::ParseIntError, path::PathBuf, str::FromStr};

use pipewire::spa::utils::dict::DictRef;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_with::{DisplayFromStr, serde_as};
pub use sottomano_system_ids::ProcessId;

use super::{DeviceDescription, OutputKind, audio_graph::CameraDevice};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GlobalId(u32);

impl GlobalId {
    #[must_use]
    pub const fn known(registry_id: u32) -> Self {
        GlobalId(registry_id)
    }
}

impl From<u32> for GlobalId {
    fn from(registry_id: u32) -> Self {
        GlobalId(registry_id)
    }
}

impl FromStr for GlobalId {
    type Err = ParseIntError;

    fn from_str(registry_text: &str) -> Result<Self, ParseIntError> {
        registry_text.parse().map(GlobalId)
    }
}

impl fmt::Display for GlobalId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjectSerial(u64);

impl ObjectSerial {
    #[must_use]
    pub const fn known(object_serial: u64) -> Self {
        ObjectSerial(object_serial)
    }
}

impl FromStr for ObjectSerial {
    type Err = ParseIntError;

    fn from_str(serial_text: &str) -> Result<Self, ParseIntError> {
        serial_text.parse().map(ObjectSerial)
    }
}

impl fmt::Display for ObjectSerial {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
pub(crate) enum MediaClass {
    #[serde(rename = "Audio/Sink")]
    AudioSink,
    #[serde(rename = "Audio/Source")]
    AudioSource,
    #[serde(rename = "Audio/Device")]
    AudioDevice,
    #[serde(rename = "Stream/Output/Audio")]
    StreamOutputAudio,
    #[serde(rename = "Stream/Input/Audio")]
    StreamInputAudio,
    #[serde(rename = "Stream/Input/Video")]
    StreamInputVideo,
    #[serde(rename = "Video/Source")]
    VideoSource,
    #[serde(rename = "Stream/Output/Video")]
    StreamOutputVideo,
    #[default]
    #[serde(other)]
    Unhandled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
pub(crate) enum DeviceApi {
    #[serde(rename = "v4l2")]
    V4l2,
    #[serde(rename = "libcamera")]
    Libcamera,
    #[default]
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
pub(crate) enum NodePassivity {
    #[serde(rename = "true")]
    Passive,
    #[default]
    #[serde(other)]
    Driving,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
pub(crate) enum MetadataName {
    #[serde(rename = "default")]
    Defaults,
    #[default]
    #[serde(other)]
    Other,
}

#[serde_as]
#[derive(Debug, Deserialize)]
pub(crate) struct GlobalSerial {
    #[serde(rename = "object.serial")]
    #[serde_as(as = "DisplayFromStr")]
    pub(crate) object_serial: ObjectSerial,
}

#[serde_as]
#[derive(Debug, Deserialize)]
pub(crate) struct NodeProps {
    #[serde(rename = "media.class", default)]
    pub(crate) media_class: MediaClass,
    #[serde(rename = "node.name")]
    pub(crate) node_name: Option<String>,
    #[serde(rename = "node.nick")]
    node_nick: Option<String>,
    #[serde(rename = "node.description")]
    node_description: Option<String>,
    #[serde(rename = "node.passive", default)]
    pub(crate) passivity: NodePassivity,
    #[serde(rename = "device.id")]
    #[serde_as(as = "Option<DisplayFromStr>")]
    pub(crate) device_id: Option<GlobalId>,
    #[serde(rename = "device.api", default)]
    pub(crate) device_api: DeviceApi,
    #[serde(rename = "card.profile.device")]
    #[serde_as(as = "Option<DisplayFromStr>")]
    pub(crate) card_profile_device: Option<u32>,
    #[serde(rename = "device.form-factor")]
    form_factor: Option<String>,
    #[serde(rename = "device.icon_name")]
    icon_name: Option<String>,
    #[serde(rename = "application.process.id")]
    #[serde_as(as = "Option<DisplayFromStr>")]
    pub(crate) process_id: Option<ProcessId>,
    #[serde(rename = "client.id")]
    #[serde_as(as = "Option<DisplayFromStr>")]
    pub(crate) client_id: Option<GlobalId>,
    #[serde(rename = "application.name")]
    application_name: Option<String>,
    #[serde(rename = "api.v4l2.path")]
    v4l2_path: Option<PathBuf>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct DeviceProps {
    #[serde(rename = "media.class", default)]
    pub(crate) media_class: MediaClass,
    #[serde(rename = "device.form-factor")]
    form_factor: Option<String>,
    #[serde(rename = "device.icon-name")]
    icon_name: Option<String>,
}

#[serde_as]
#[derive(Debug, Deserialize)]
pub(crate) struct ClientProps {
    #[serde(rename = "application.process.id")]
    #[serde_as(as = "Option<DisplayFromStr>")]
    pub(crate) process_id: Option<ProcessId>,
    #[serde(rename = "application.name")]
    application_name: Option<String>,
}

impl ClientProps {
    pub(crate) fn application(&self) -> ApplicationName {
        self.application_name
            .as_deref()
            .map_or(ApplicationName::Unnamed, ApplicationName::from)
    }
}

impl From<&str> for ApplicationName {
    fn from(name: &str) -> Self {
        if name.is_empty() {
            ApplicationName::Unnamed
        } else {
            ApplicationName::Named(name.to_owned())
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ApplicationName {
    Named(String),
    #[default]
    Unnamed,
}

#[derive(Debug, Deserialize)]
pub(crate) struct MetadataProps {
    #[serde(rename = "metadata.name", default)]
    pub(crate) metadata_name: MetadataName,
}

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct DefaultNodeTarget {
    pub(crate) name: String,
}

impl NodeProps {
    pub(crate) fn camera_device(&self) -> CameraDevice {
        self.v4l2_path
            .clone()
            .map_or(CameraDevice::Unpathed, CameraDevice::Path)
    }

    pub(crate) fn application(&self) -> ApplicationName {
        self.application_name
            .as_deref()
            .map_or(ApplicationName::Unnamed, ApplicationName::from)
    }

    pub(crate) fn output_kind(&self) -> Option<OutputKind> {
        self.form_factor
            .as_deref()
            .and_then(OutputKind::form_factor_kind)
            .or_else(|| {
                self.icon_name
                    .as_deref()
                    .and_then(OutputKind::icon_name_kind)
            })
    }

    pub(crate) fn description(&self) -> DeviceDescription {
        self.node_description
            .as_deref()
            .or(self.node_nick.as_deref())
            .filter(|description| !description.is_empty())
            .map_or(DeviceDescription::Undescribed, |description| {
                DeviceDescription::Described(description.to_owned())
            })
    }
}

impl DeviceProps {
    pub(crate) fn output_kind(&self) -> Option<OutputKind> {
        self.form_factor
            .as_deref()
            .and_then(OutputKind::form_factor_kind)
            .or_else(|| {
                self.icon_name
                    .as_deref()
                    .and_then(OutputKind::icon_name_kind)
            })
    }
}

pub(crate) fn decoded_props<Props: DeserializeOwned>(
    props: &DictRef,
    object: &str,
) -> Option<Props> {
    serde_json::from_value(serde_json::Value::Object(
        props
            .iter()
            .map(|(key, value)| (key.to_owned(), serde_json::Value::String(value.to_owned())))
            .collect(),
    ))
    .inspect_err(|error| {
        tracing::warn!(object, error = %error, "audio: undecodable pipewire properties");
    })
    .ok()
}
