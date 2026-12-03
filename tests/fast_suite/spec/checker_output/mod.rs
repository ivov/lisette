use crate::_harness::checker_output::checker_output;

macro_rules! checker_output_test {
    ($name:ident) => {
        #[test]
        fn $name() {
            let source = include_str!(concat!(stringify!($name), ".lis"));
            insta::with_settings!({
                prepend_module_to_snapshot => false,
                omit_expression => true,
            }, {
                insta::assert_snapshot!(
                    concat!("checker_output_", stringify!($name)),
                    checker_output(source)
                );
            });
        }
    };
}

checker_output_test!(aliases);
checker_output_test!(literals_through_aliases);
checker_output_test!(bounds);
checker_output_test!(calls);
checker_output_test!(go_interop);
checker_output_test!(never);
checker_output_test!(patterns);
checker_output_test!(writability);
checker_output_test!(rebind_then_write_through);
