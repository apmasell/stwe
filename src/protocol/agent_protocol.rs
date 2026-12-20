use russh::keys::ssh_encoding::{Decode, Decoder, Encode, Reader, Writer};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeSet;
use std::error::Error;

#[derive(Debug, Eq, PartialEq)]
pub enum AgentRequest {
    Identities,
    Sign {
        key: Vec<u8>,
        data: Vec<u8>,
        flags: u32,
    },
    Raw(Vec<u8>),
}
#[derive(Debug, Deserialize, Serialize, Eq, PartialEq, PartialOrd, Ord)]
pub struct Identity {
    pub key: Vec<u8>,
    pub comment: Vec<u8>,
}

#[derive(Debug, Eq, PartialEq)]
pub enum AgentResponse {
    Failure,
    Success,
    Identities(BTreeSet<Identity>),
    Sign(Vec<u8>),
    ExtensionFailure,
    ExtensionResponse(Vec<u8>, Vec<u8>),
}
impl Encode for AgentRequest {
    fn encoded_len(&self) -> Result<usize, russh::keys::ssh_encoding::Error> {
        Ok(match self {
            AgentRequest::Identities => 1,
            AgentRequest::Sign { key, data, flags } => {
                1 + key.encoded_len()? + data.encoded_len()? + flags.encoded_len()?
            }
            AgentRequest::Raw(data) => data.len(),
        })
    }

    fn encode(&self, writer: &mut impl Writer) -> Result<(), russh::keys::ssh_encoding::Error> {
        match self {
            AgentRequest::Identities => {
                11_u8.encode(writer)?;
            }
            AgentRequest::Sign { key, data, flags } => {
                13_u8.encode(writer)?;
                key.encode(writer)?;
                data.encode(writer)?;
                flags.encode(writer)?;
            }
            AgentRequest::Raw(data) => {
                writer.write(&data)?;
            }
        }
        Ok(())
    }
}
impl Decode for AgentRequest {
    type Error = Box<dyn Error + Send + Sync>;

    fn decode(reader: &mut Decoder<impl Reader>) -> Result<Self, Self::Error> {
        let mut ty = [0; 1];
        reader.read(&mut ty)?;
        match ty[0] {
            11 => Ok(AgentRequest::Identities),
            13 => {
                let key = Decode::decode(reader)?;
                let data = Decode::decode(reader)?;
                let flags = Decode::decode(reader)?;
                Ok(AgentRequest::Sign { key, data, flags })
            }
            r => {
                let mut data = vec![0_u8; reader.remaining_len() + 1];
                data[0] = r;
                if data.len() > 1 {
                    reader.read(&mut data[1..])?;
                }
                Ok(AgentRequest::Raw(data))
            }
        }
    }
}
impl<'de> Deserialize<'de> for AgentRequest {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        use serde::de::Error;
        let mut reader = Decoder::from_bytes(<&'de [u8]>::deserialize(deserializer)?)
            .map_err(|e| D::Error::custom(e))?;
        let result = Self::decode(&mut reader).map_err(|e| D::Error::custom(e))?;
        reader.ensure_finished().map_err(|e| D::Error::custom(e))?;
        Ok(result)
    }
}
impl Serialize for AgentRequest {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        use serde::ser::Error;
        let mut output = Vec::new();
        self.encode(&mut output).map_err(|e| S::Error::custom(e))?;
        serializer.serialize_bytes(output.as_slice())
    }
}
impl Encode for AgentResponse {
    fn encoded_len(&self) -> Result<usize, russh::keys::ssh_encoding::Error> {
        Ok(match self {
            AgentResponse::Failure => 1,
            AgentResponse::Success => 1,
            AgentResponse::ExtensionFailure => 1,
            AgentResponse::ExtensionResponse(ty, data) => {
                1 + ty.encoded_len()? + data.encoded_len()?
            }
            AgentResponse::Sign(signature) => 1 + signature.encoded_len()?,
            AgentResponse::Identities(identities) => {
                let mut len = 5;
                for identity in identities {
                    len += identity.encoded_len()?;
                }
                len
            }
        })
    }

    fn encode(&self, writer: &mut impl Writer) -> Result<(), russh::keys::ssh_encoding::Error> {
        match self {
            AgentResponse::Failure => {
                5_u8.encode(writer)?;
            }
            AgentResponse::Success => {
                6_u8.encode(writer)?;
            }
            AgentResponse::ExtensionFailure => {
                28_u8.encode(writer)?;
            }
            AgentResponse::ExtensionResponse(ty, data) => {
                29_u8.encode(writer)?;
                ty.encode(writer)?;
                data.encode(writer)?;
            }
            AgentResponse::Sign(signature) => {
                14_u8.encode(writer)?;
                signature.encode(writer)?;
            }
            AgentResponse::Identities(identities) => {
                12_u8.encode(writer)?;
                (identities.len() as u32).encode(writer)?;
                for identity in identities {
                    identity.encode(writer)?;
                }
            }
        }
        Ok(())
    }
}
impl Decode for AgentResponse {
    type Error = Box<dyn Error + Send + Sync>;

    fn decode(reader: &mut Decoder<impl Reader>) -> Result<Self, Self::Error> {
        let mut ty = [0; 1];
        reader.read(&mut ty)?;
        match ty[0] {
            5 => Ok(AgentResponse::Failure),
            6 => Ok(AgentResponse::Success),
            12 => {
                let length = u32::decode(reader)?;
                let mut identities = BTreeSet::new();
                for _ in 0..length {
                    identities.insert(Identity::decode(reader)?);
                }
                Ok(AgentResponse::Identities(identities))
            }
            14 => Ok(AgentResponse::Sign(Decode::decode(reader)?)),
            28 => Ok(AgentResponse::ExtensionFailure),
            29 => {
                let ty = Decode::decode(reader)?;
                let data = Decode::decode(reader)?;
                Ok(AgentResponse::ExtensionResponse(ty, data))
            }
            _ => Err("Unknown agent response".into()),
        }
    }
}
impl<'de> Deserialize<'de> for AgentResponse {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        use serde::de::Error;
        let mut reader = Decoder::from_bytes(<&'de [u8]>::deserialize(deserializer)?)
            .map_err(|e| D::Error::custom(e))?;
        let result = Self::decode(&mut reader).map_err(|e| D::Error::custom(e))?;
        reader.ensure_finished().map_err(|e| D::Error::custom(e))?;
        Ok(result)
    }
}
impl Serialize for AgentResponse {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        use serde::ser::Error;
        let mut output = Vec::new();
        self.encode(&mut output).map_err(|e| S::Error::custom(e))?;
        serializer.serialize_bytes(output.as_slice())
    }
}
impl Encode for Identity {
    fn encoded_len(&self) -> Result<usize, russh::keys::ssh_encoding::Error> {
        Ok(self.key.encoded_len()? + self.comment.encoded_len()?)
    }

    fn encode(&self, writer: &mut impl Writer) -> Result<(), russh::keys::ssh_encoding::Error> {
        self.key.encode(writer)?;
        self.comment.encode(writer)?;
        Ok(())
    }
}
impl Decode for Identity {
    type Error = russh::keys::ssh_encoding::Error;

    fn decode(reader: &mut Decoder<impl Reader>) -> Result<Self, Self::Error> {
        let key = Decode::decode(reader)?;
        let comment = Decode::decode(reader)?;
        Ok(Identity { key, comment })
    }
}
