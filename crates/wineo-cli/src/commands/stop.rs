use std::process::ExitCode;
use wineo_core::text::Message;

use crate::cancel;
use crate::commands::transfer::Cancellation;
use crate::language::{self, tr};
use wineo_core::launch::{self, StopAction, StopOutcome};
use wineo_core::paths::Paths;

#[derive(clap::Args)]
pub struct Args {
    /// Environment to stop
    #[arg(add = clap_complete::ArgValueCompleter::new(crate::completion::environments))]
    name: String,

    /// Kill everything in the prefix right away instead of asking programs to close
    #[arg(long)]
    force: bool,
}

pub fn run(paths: &Paths, args: Args) -> anyhow::Result<ExitCode> {
    let name = &args.name;
    let token = wineo_core::cancel::Token::new();
    let mut cancellation = None;
    let mut signal_error = None;
    let result = launch::stop_with(paths, name, args.force, &token, |event| match event {
        launch::StopEvent::WaitingHook => match Cancellation::with_token(&token) {
            Ok(listener) => cancellation = Some(listener),
            Err(err) => {
                signal_error = Some(err);
                token.cancel();
            }
        },
        // A forced program stop still runs after, so say how to kill it too.
        launch::StopEvent::WaitingAfter if args.force => {
            eprintln!("{}", tr!("stop-waiting-after-force"));
        }
        launch::StopEvent::WaitingAfter => eprintln!("{}", tr!("stop-waiting-after")),
    });
    drop(cancellation);
    if let Some(err) = signal_error {
        return Err(err);
    }
    let outcome = match result {
        Err(err) if cancel::core(&err) => {
            return Ok(cancel::exit_code());
        }
        result => result?,
    };
    match outcome {
        StopOutcome::Stopped { messages, action } => {
            print_messages(messages);
            match action {
                StopAction::BeforeCanceled => println!("{}", tr!("stop-before-canceled")),
                StopAction::AfterKilled => println!("{}", tr!("stop-after-killed")),
                StopAction::AfterWaited => println!("{}", tr!("stop-after-finished")),
                StopAction::Run => println!("{}", tr!("stop-stopped", name = name)),
            }
        }
        StopOutcome::NotRunning { messages } => {
            print_messages(messages);
            eprintln!("{}", tr!("stop-not-running", name = name));
        }
        StopOutcome::CleanedUp { messages } => print_messages(messages),
        StopOutcome::Unresolved { messages } => {
            print_messages(messages);
            return Ok(ExitCode::FAILURE);
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn print_messages(messages: Vec<Message>) {
    for message in messages {
        eprintln!("{}", language::message(&message).whole());
    }
}
