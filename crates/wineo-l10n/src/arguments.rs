//! Which arguments a message takes, read from its syntax tree.

use std::collections::BTreeSet;

use fluent_syntax::ast::{Expression, InlineExpression, Pattern, PatternElement};
#[cfg(feature = "check")]
use fluent_syntax::ast::{Variant, VariantKey};

/// Adds the name of every argument `pattern` uses, in any variant.
pub(crate) fn of_pattern(pattern: &Pattern<&str>, args: &mut BTreeSet<String>) {
    for element in &pattern.elements {
        if let PatternElement::Placeable { expression } = element {
            of_expression(expression, args);
        }
    }
}

fn of_expression(expression: &Expression<&str>, args: &mut BTreeSet<String>) {
    match expression {
        Expression::Select { selector, variants } => {
            of_inline(selector, args);
            for variant in variants {
                of_pattern(&variant.value, args);
            }
        }
        Expression::Inline(inline) => of_inline(inline, args),
    }
}

fn of_inline(inline: &InlineExpression<&str>, args: &mut BTreeSet<String>) {
    match inline {
        InlineExpression::VariableReference { id } => {
            args.insert(id.name.to_owned());
        }
        InlineExpression::FunctionReference { arguments, .. } => {
            for positional in &arguments.positional {
                of_inline(positional, args);
            }
            for named in &arguments.named {
                of_inline(&named.value, args);
            }
        }
        InlineExpression::Placeable { expression } => of_expression(expression, args),
        _ => {}
    }
}

/// What a message does with its arguments.
#[cfg(feature = "check")]
#[derive(Default)]
pub(crate) struct Uses {
    /// Those that pick a plural form.
    pub(crate) plural: BTreeSet<String>,
    /// Those that show, on their own or through a function.
    pub(crate) shown: BTreeSet<String>,
}

#[cfg(feature = "check")]
impl Uses {
    pub(crate) fn of_pattern(&mut self, pattern: &Pattern<&str>) {
        for element in &pattern.elements {
            if let PatternElement::Placeable { expression } = element {
                self.of_expression(expression);
            }
        }
    }

    fn of_expression(&mut self, expression: &Expression<&str>) {
        match expression {
            Expression::Select { selector, variants } => {
                if is_plural(variants) {
                    of_inline(selector, &mut self.plural);
                }
                for variant in variants {
                    self.of_pattern(&variant.value);
                }
            }
            Expression::Inline(InlineExpression::Placeable { expression }) => {
                self.of_expression(expression);
            }
            Expression::Inline(inline) => of_inline(inline, &mut self.shown),
        }
    }
}

/// Whether `variants` are plural forms, not words an argument can be. `other`
/// says so only by itself, since a choice of words has one too.
#[cfg(feature = "check")]
pub(crate) fn is_plural(variants: &[Variant<&str>]) -> bool {
    let form = |variant: &Variant<&str>| match &variant.key {
        VariantKey::Identifier { name } => matches!(*name, "zero" | "one" | "two" | "few" | "many"),
        VariantKey::NumberLiteral { .. } => true,
    };
    let other = |variant: &Variant<&str>| matches!(variant.key, VariantKey::Identifier { name } if name == "other");
    variants.iter().any(form) || variants.iter().all(other)
}
