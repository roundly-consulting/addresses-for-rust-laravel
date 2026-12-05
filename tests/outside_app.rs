//! Outside a running application the helper returns an error instead of panicking.

use addresses_for_rust_laravel::addresses;
use package_toolkit_for_rust_laravel::app::NoApplication;

#[tokio::test]
async fn the_helper_errors_outside_an_application() {
    let Err(error) = addresses().await else {
        panic!("addresses() outside an application must fail");
    };
    let addresses_for_rust_laravel::AddressesError::Framework(inner) = error else {
        panic!("expected the framework error, got {error:?}");
    };
    assert!(inner.downcast_ref::<NoApplication>().is_some());
}
