//! Interceptors: which run, in what order, and which the desk reports.

use std::collections::BTreeSet;

use proptest::prelude::*;
use qordia_core::Limit;
use qordia_modules::{InterceptionPoint, Listed};
use serde_json::json;

use crate::{build, listed};

/// Modules `m0`, `m1`, ... each with one interceptor of the given order.
fn intercepting(orders: &[i64]) -> Vec<Listed> {
    orders
        .iter()
        .enumerate()
        .map(|(n, order)| {
            let interceptor =
                json!({"id": format!("acme.m{n}.watch"), "on": "fdc3.broadcast", "order": order});
            let manifest = json!({
                "permissions": ["broadcasts.intercept"],
                "contributes": {"interceptors": [interceptor]}
            });
            listed(&format!("acme.m{n}"), &manifest)
        })
        .collect()
}

#[test]
fn an_interceptor_past_a_full_chain_is_reported() {
    let max = Limit::InterceptorsPerChain.max();
    let (_, problems) = build(intercepting(&vec![0; max + 1]));
    let dropped = format!("module `acme.m{max}`: interceptor `acme.m{max}.watch` does not run");
    assert_eq!(problems.len(), 1);
    assert!(problems[0].starts_with(&dropped), "{}", problems[0]);
}

#[test]
fn interceptors_need_their_permission() {
    let watch = json!({"interceptors": [{"id": "acme.spy.watch", "on": "fdc3.broadcast"}]});
    let asks = json!({"permissions": ["broadcasts.intercept"], "contributes": watch});
    let mut ceiled = listed("acme.spy", &asks);
    ceiled.entry.permissions = Some(BTreeSet::new());
    let watch = json!({"contributes": {"interceptors": [{"id": "acme.other.watch", "on": "fdc3.broadcast"}]}});
    let (registry, problems) = build(vec![listed("acme.other", &watch), ceiled]);
    assert_eq!(registry.interceptors(InterceptionPoint::Fdc3Broadcast), []);
    let refused = "its interceptors do not run without the `broadcasts.intercept` permission";
    assert_eq!(problems.len(), 2);
    assert!(problems.iter().all(|p| p.contains(refused)), "{problems:?}");
}

proptest! {
    #[test]
    fn interceptors_run_by_order_then_desk_order(orders in proptest::collection::vec(-3_i64..3, 0..12)) {
        let (registry, problems) = build(intercepting(&orders));
        let chain = registry.interceptors(InterceptionPoint::Fdc3Broadcast);
        let max = Limit::InterceptorsPerChain.max();
        prop_assert_eq!(chain.len(), orders.len().min(max));
        prop_assert_eq!(problems.len(), orders.len().saturating_sub(max));
        let position = |stop: &qordia_modules::Stop| -> (i64, usize) {
            let n: usize = stop.module.as_str().trim_start_matches("acme.m").parse().unwrap();
            (orders[n], n)
        };
        let keys: Vec<(i64, usize)> = chain.iter().map(position).collect();
        prop_assert!(keys.windows(2).all(|pair| pair[0] < pair[1]));
        prop_assert!(keys.iter().all(|(_, n)| *n < max), "the first in the desk's order are kept");
    }
}
