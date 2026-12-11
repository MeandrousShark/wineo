//! Switching the process's language, in a test binary of its own, since
//! every other test expects the process to stay in `en-US`.

use wineo_l10n::{Catalog, active, find, generation, register, set_active, shared, tr};

#[test]
fn switching_bumps_the_generation_and_changes_every_thread() {
    assert_eq!(active().tag, "en-US");
    let start = generation();

    set_active(find("en-x-pirate").unwrap());
    let switched = generation();
    assert!(switched > start);
    assert_eq!(shared::yes(), "aye");
    let elsewhere = std::thread::spawn(shared::yes).join().unwrap();
    assert_eq!(elsewhere, "aye");

    set_active(find("en-x-pirate").unwrap());
    assert_eq!(
        generation(),
        switched,
        "the same language again isn't a switch"
    );

    let catalogs = [
        Catalog {
            tag: "en-US",
            file: "en-US/extra.ftl",
            source: "extra-greeting = Hello\n",
        },
        Catalog {
            tag: "en-x-pirate",
            file: "en-x-pirate/extra.ftl",
            source: "extra-greeting = Ahoy\n",
        },
    ];
    register(&catalogs);
    let registered = generation();
    assert!(registered > switched);
    assert_eq!(tr!("extra-greeting"), "Ahoy");
    register(&catalogs);
    assert_eq!(
        generation(),
        registered,
        "registering twice changes nothing"
    );

    set_active(find("en-US").unwrap());
    assert!(generation() > registered);
    assert_eq!(tr!("extra-greeting"), "Hello");
    assert_eq!(shared::yes(), "yes");
}
