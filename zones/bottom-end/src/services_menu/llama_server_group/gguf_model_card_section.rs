use sottomano_surfaces::{
    glyph_icons::simple_icons::SimpleIcon,
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
};
use sottomano_system_readings::ai_usage_spend::gguf_header_model_card::{
    BaseModel, GgufModelCard, hugging_face_repository,
};

fn filled_text(text: &str) -> Option<&str> {
    Some(text).filter(|text| !text.is_empty())
}

fn hugging_face_link(label: String, url: &str) -> ValueCell {
    ValueCell::BrandedLink {
        label,
        url: url.to_owned(),
        glyph: SimpleIcon::HuggingFace.into(),
    }
}

fn repository_link(url: &str) -> Option<ValueCell> {
    hugging_face_repository(url).map(|repository| hugging_face_link(repository.to_owned(), url))
}

fn base_model_row(base_model: &BaseModel) -> LabeledValue {
    let label = [base_model.organization.as_str(), base_model.name.as_str()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let value = match hugging_face_repository(&base_model.repository_url) {
        Some(_) => hugging_face_link(label, &base_model.repository_url),
        None => ValueCell::from(label),
    };
    LabeledValue::new("Base model", value)
}

fn license_cell(card: &GgufModelCard) -> Option<ValueCell> {
    let license = filled_text(&card.license)?;
    Some(match filled_text(&card.license_link) {
        Some(license_link) => ValueCell::Link {
            label: license.to_owned(),
            url: license_link.to_owned(),
        },
        None => ValueCell::from(license),
    })
}

fn gguf_metadata_rows(card: &GgufModelCard) -> Vec<LabeledValue> {
    let identity_rows = [
        filled_text(&card.name).map(|model_name| LabeledValue::new("Name", model_name)),
        filled_text(&card.size_label)
            .map(|parameter_count| LabeledValue::new("Parameters", parameter_count)),
        license_cell(card).map(|license_cell| LabeledValue::new("License", license_cell)),
        filled_text(&card.quantized_by)
            .map(|quantizer_name| LabeledValue::new("Quantized by", quantizer_name)),
        repository_link(&card.repository_url)
            .map(|repository_link| LabeledValue::new("GGUF repository", repository_link)),
        repository_link(&card.source_url)
            .map(|source_link| LabeledValue::new("Source", source_link)),
    ]
    .into_iter()
    .flatten();
    let lineage_rows = card.base_models.iter().map(base_model_row);
    let tags = (!card.tags.is_empty()).then(|| LabeledValue::new("Tags", card.tags.join(", ")));
    let description = filled_text(&card.description).map(|description| {
        LabeledValue::new("Description", ValueCell::Hint(description.to_owned()))
    });
    identity_rows
        .chain(lineage_rows)
        .chain(tags)
        .chain(description)
        .collect()
}

pub fn gguf_model_card_section(gguf_model_card: &GgufModelCard) -> SectionBody {
    let metadata_rows = gguf_metadata_rows(gguf_model_card);
    if metadata_rows.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("the model file has no metadata".into()),
        };
    }
    SectionBody::from(dictionary_table(metadata_rows))
}
