//! `azoth template` - the typed `CO2CaptureTemplate.create` flowsheet plan.

use azoth_core::units::{kelvins, kilograms_per_second, pascals};
use azoth_process::{Co2CaptureBasis, co2_capture_template_plan};

use crate::cli::TemplateArgs;

/// The rendered plan and the preflight notice a shell prints to stderr.
pub struct Outcome {
    pub text: String,
    pub warning: Option<String>,
}

/// Build the plan from the CLI basis and render it.
///
/// # Errors
/// Whatever the builder refuses, as its message; or a TOML/JSON encoding failure.
pub fn build(args: &TemplateArgs) -> Result<Outcome, String> {
    let basis = Co2CaptureBasis {
        feed_components: args.feed_components.clone(),
        feed_z: args.feed_z.clone(),
        feed_pressure: args.feed_pressure.map(pascals),
        feed_temperature: args.feed_temperature.map(kelvins),
        feed_flow_rate: args.feed_flow_rate.map(kilograms_per_second),
        amine_type: args.amine_type.clone(),
        amine_concentration: args.amine_concentration,
        reboiler_temperature: args.reboiler_temperature.map(kelvins),
        lean_amine_temperature: args.lean_amine_temperature.map(kelvins),
        co2_removal_target: args.co2_removal_target,
        absorber_stages: args.absorber_stages,
    };
    let plan = co2_capture_template_plan(&basis).map_err(|error| error.to_string())?;
    if args.json {
        let mut text = plan.to_json().map_err(|error| error.to_string())?;
        text.push('\n');
        Ok(Outcome {
            text,
            warning: None,
        })
    } else {
        let text = plan.to_toml().map_err(|error| error.to_string())?;
        let warning = if plan.preflight.runnable {
            None
        } else {
            let reasons: Vec<String> = plan
                .preflight
                .unimplemented
                .iter()
                .map(|unit| {
                    format!(
                        "{} ({}) is unimplemented: {}",
                        unit.instance, unit.neqsim_class, unit.reason
                    )
                })
                .collect();
            Some(format!("plan is not runnable: {}", reasons.join("; ")))
        };
        Ok(Outcome { text, warning })
    }
}
