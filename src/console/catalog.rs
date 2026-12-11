//! The Console /api/v1/models catalog, narrowed to audio chat models Hex
//! can serve through its one OpenAI Chat Completions endpoint, with each
//! model's declared reasoning efforts.

use serde_json::Value;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RemoteModel {
    pub provider_key: String,
    pub model_id: String,
    pub name: String,
    /// Whether the catalog declares JPEG or generic image input.
    pub image_input: bool,
    /// `capabilities.reasoning.effort` IDs in catalog order when the model
    /// supports reasoning; empty means Default only.
    pub variants: Vec<String>,
}

impl RemoteModel {
    /// The model ID Console's unified inference router expects. Managed
    /// OpenCode models alone are bare; Go and every BYOK provider are scoped.
    pub fn wire_model(&self) -> String {
        wire_model(&self.provider_key, &self.model_id)
    }

    pub fn matches(&self, provider_key: &str, model_id: &str) -> bool {
        self.provider_key == provider_key && self.model_id == model_id
    }
}

pub fn wire_model(provider_key: &str, model_id: &str) -> String {
    if provider_key == "opencode" {
        model_id.to_owned()
    } else {
        format!("{provider_key}/{model_id}")
    }
}

pub(crate) fn parse(document: &Value, require_image: bool) -> Result<Vec<RemoteModel>, String> {
    let providers = document
        .as_object()
        .ok_or_else(|| "Console's model catalog is not an object".to_string())?;
    let mut models = Vec::new();
    for (provider_key, provider) in providers {
        let Some(entries) = provider.get("models").and_then(Value::as_object) else {
            continue;
        };
        for (model_id, model) in entries {
            if !has_audio_api(model)
                || model.get("type").and_then(Value::as_str) != Some("chat")
                || model.get("status").and_then(Value::as_str) == Some("deprecated")
                || (provider_key == "opencode" && free_only(model.get("cost")))
                || !accepts_input(model, "audio", "wav")
                || !declares_text_output(model)
                || (require_image && !accepts_input(model, "image", "jpeg"))
            {
                continue;
            }
            if let Some(id) = model.get("id").and_then(Value::as_str)
                && id != model_id
            {
                // The selection key and model's own ID must not diverge: one
                // is persisted and the other is sent on the wire.
                continue;
            }
            let name = model
                .get("name")
                .and_then(Value::as_str)
                .filter(|name| !name.is_empty())
                .unwrap_or(model_id)
                .to_owned();
            models.push(RemoteModel {
                provider_key: provider_key.clone(),
                model_id: model_id.clone(),
                name,
                image_input: accepts_input(model, "image", "jpeg"),
                variants: reasoning_variants(model),
            });
        }
    }
    models.sort_by(|left, right| {
        (&left.provider_key, &left.model_id).cmp(&(&right.provider_key, &right.model_id))
    });
    Ok(models)
}

/// Whether the catalog routes this model through an audio chat API Hex can
/// address. The request itself is always one OpenAI Chat Completions call.
fn has_audio_api(model: &Value) -> bool {
    model
        .get("api")
        .and_then(Value::as_object)
        .is_some_and(|api| {
            api.contains_key("chat-completions") || api.contains_key("generate-content")
        })
}

fn accepts_input(model: &Value, kind: &str, subtype: &str) -> bool {
    let generic = format!("{kind}/*");
    let exact = format!("{kind}/{subtype}");
    model
        .get("modalities")
        .and_then(|modalities| modalities.get("input"))
        .and_then(Value::as_array)
        .is_some_and(|input| {
            input
                .iter()
                .filter_map(Value::as_str)
                .any(|mime| mime == kind || mime == generic || mime == exact)
        })
}

fn declares_text_output(model: &Value) -> bool {
    model
        .get("modalities")
        .and_then(|modalities| modalities.get("output"))
        .and_then(Value::as_array)
        .is_some_and(|output| {
            output
                .iter()
                .filter_map(Value::as_str)
                .any(|mime| matches!(mime, "text" | "text/*" | "text/plain"))
        })
}

/// `capabilities.reasoning.effort` when the catalog declares reasoning
/// support: trimmed non-empty IDs, without its "default" pseudo-choice, in
/// the catalog's order and once each.
fn reasoning_variants(model: &Value) -> Vec<String> {
    let Some(reasoning) = model
        .get("capabilities")
        .and_then(|capabilities| capabilities.get("reasoning"))
    else {
        return Vec::new();
    };
    if reasoning.get("supported").and_then(Value::as_bool) != Some(true) {
        return Vec::new();
    }
    let mut variants: Vec<String> = Vec::new();
    for effort in reasoning
        .get("effort")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|effort| !effort.is_empty() && !effort.eq_ignore_ascii_case("default"))
    {
        if !variants.iter().any(|known| known.as_str() == effort) {
            variants.push(effort.to_owned());
        }
    }
    variants
}

/// models.dev v2 prices live below cost, with price leaves and cache
/// read/write amounts. A priced model whose every such charge is zero is the
/// Free-only tier; an unpriced BYOK entry is not classified as Free.
fn free_only(cost: Option<&Value>) -> bool {
    let mut charges = Vec::new();
    if let Some(cost) = cost {
        collect_charges(cost, &mut charges);
    }
    !charges.is_empty() && charges.iter().all(|charge| *charge == 0.0)
}

fn collect_charges(value: &Value, charges: &mut Vec<f64>) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                if key == "price" || key == "read" || key == "write" {
                    if let Some(number) = value.as_f64() {
                        charges.push(number);
                    }
                } else {
                    collect_charges(value, charges);
                }
            }
        }
        Value::Array(values) => {
            for value in values {
                collect_charges(value, charges);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn model(protocol: &str) -> Value {
        json!({
            "id": "audio-model",
            "name": "Audio model",
            "type": "chat",
            "status": "active",
            "modalities": {"input": ["text", "audio/wav", "image/jpeg"], "output": ["text"]},
            "cost": {"text": {"input": {"price": 1.0, "cache": {"read": 0.1}}, "output": {"price": 2.0}}},
            "api": {protocol: {"base_url": "https://opencode.ai/inference/openai/v1"}}
        })
    }

    fn catalog(model: Value) -> Value {
        json!({"opencode": {"id": "opencode", "name": "OpenCode", "models": {"audio-model": model}}})
    }

    #[test]
    fn model_ids_follow_managed_go_and_byok_routing() {
        assert_eq!(wire_model("opencode", "gemini-x"), "gemini-x");
        assert_eq!(wire_model("opencode-go", "glm-x"), "opencode-go/glm-x");
        assert_eq!(
            wire_model("console-openai", "gpt-x"),
            "console-openai/gpt-x"
        );
    }

    #[test]
    fn catalog_keeps_only_supported_audio_chat_models() {
        let parsed = parse(&catalog(model("chat-completions")), false).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].wire_model(), "audio-model");

        assert_eq!(
            parse(&catalog(model("generate-content")), false)
                .unwrap()
                .len(),
            1
        );

        for unsupported in ["responses", "messages", "transcriptions"] {
            assert!(
                parse(&catalog(model(unsupported)), false)
                    .unwrap()
                    .is_empty()
            );
        }
    }

    #[test]
    fn catalog_filters_deprecated_free_and_missing_modalities() {
        let mut deprecated = model("chat-completions");
        deprecated["status"] = json!("deprecated");
        assert!(parse(&catalog(deprecated), false).unwrap().is_empty());

        let mut free = model("chat-completions");
        free["cost"] =
            json!({"text": {"input": {"price": 0, "cache": {"read": 0}}, "output": {"price": 0}}});
        assert!(parse(&catalog(free), false).unwrap().is_empty());

        let mut no_audio = model("chat-completions");
        no_audio["modalities"]["input"] = json!(["text", "image/png"]);
        assert!(parse(&catalog(no_audio), false).unwrap().is_empty());

        let mut unpriced_byok = model("chat-completions");
        unpriced_byok.as_object_mut().unwrap().remove("cost");
        assert_eq!(parse(&catalog(unpriced_byok), false).unwrap().len(), 1);
    }

    #[test]
    fn screenshot_context_requires_an_image_input() {
        let parsed = parse(&catalog(model("generate-content")), true).unwrap();
        assert_eq!(parsed.len(), 1);
        let mut generic = model("generate-content");
        generic["modalities"]["input"] = json!(["text", "image", "audio"]);
        assert_eq!(parse(&catalog(generic), true).unwrap().len(), 1);
        let mut audio_only = model("generate-content");
        audio_only["modalities"]["input"] = json!(["text", "audio/*"]);
        assert!(
            parse(&catalog(audio_only.clone()), true)
                .unwrap()
                .is_empty()
        );
        audio_only["modalities"]["input"] = json!(["text", "audio/*", "image/jpeg"]);
        assert_eq!(parse(&catalog(audio_only.clone()), true).unwrap().len(), 1);
        audio_only["modalities"]["input"] = json!(["text", "audio/mpeg", "image/jpeg"]);
        assert!(parse(&catalog(audio_only), false).unwrap().is_empty());
        let mut jpeg_only = model("generate-content");
        jpeg_only["modalities"]["input"] = json!(["text", "audio/wav", "image/jpeg"]);
        assert_eq!(parse(&catalog(jpeg_only.clone()), true).unwrap().len(), 1);
        jpeg_only["modalities"]["input"] = json!(["text", "audio/wav", "image/png"]);
        assert!(parse(&catalog(jpeg_only), true).unwrap().is_empty());
        let mut no_text = model("generate-content");
        no_text["modalities"]["output"] = json!(["audio"]);
        assert!(parse(&catalog(no_text), false).unwrap().is_empty());
    }

    #[test]
    fn zero_priced_byok_and_self_hosted_models_stay_available() {
        let mut byok = catalog(model("chat-completions"));
        let provider = byok.as_object_mut().unwrap().remove("opencode").unwrap();
        byok["console-self-hosted"] = provider;
        byok["console-self-hosted"]["models"]["audio-model"]["cost"] =
            json!({"text": {"input": {"price": 0, "cache": {"read": 0}}, "output": {"price": 0}}});
        assert_eq!(parse(&byok, false).unwrap().len(), 1);
    }

    #[test]
    fn reasoning_efforts_are_trimmed_deduped_and_skip_default() {
        let mut reasoned = model("chat-completions");
        reasoned["capabilities"] = json!({
            "reasoning": {
                "supported": true,
                "effort": [" low ", "high", "default", "low", "", "medium", "HIGH"]
            }
        });
        let parsed = parse(&catalog(reasoned), false).unwrap();
        assert_eq!(parsed[0].variants, ["low", "high", "medium", "HIGH"]);

        let mut unsupported = model("chat-completions");
        unsupported["capabilities"] = json!({
            "reasoning": {"supported": false, "effort": ["low", "high"]}
        });
        assert!(
            parse(&catalog(unsupported), false).unwrap()[0]
                .variants
                .is_empty()
        );

        let mut absent = model("chat-completions");
        absent.as_object_mut().unwrap().remove("capabilities");
        assert!(
            parse(&catalog(absent), false).unwrap()[0]
                .variants
                .is_empty()
        );
    }

    #[test]
    fn a_nonzero_cache_charge_is_not_free_only() {
        let mut cached = model("chat-completions");
        cached["cost"] = json!({"text": {"input": {"price": 0, "cache": {"read": 0.01}}, "output": {"price": 0}}});
        assert_eq!(parse(&catalog(cached), false).unwrap().len(), 1);
    }
}
