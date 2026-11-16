// src/semantics/patterns.rs

use crate::ast::nodes::*;
use crate::source::SourceSpan;

use super::analyzer::Analyzer;
use super::errors::{SemanticError, SemanticResult};
use super::types::Type;

use std::collections::HashMap;

/// Determine whether every value matched by `candidate` is also matched
/// by `previous`. Source spans are deliberately ignored.
fn pattern_covers(previous: &SpannedMatchPattern, candidate: &SpannedMatchPattern) -> bool {
    match (&previous.node, &candidate.node) {
        // A wildcard or binding covers every possible candidate.
        (MatchPattern::Wildcard | MatchPattern::Binding(_), _) => true,

        // A previous OR pattern covers a candidate if any alternative does.
        (MatchPattern::Or(alternatives), _) => alternatives
            .iter()
            .any(|alternative| pattern_covers(alternative, candidate)),

        // A candidate OR pattern is covered only if every alternative
        // is covered by the previous pattern.
        (_, MatchPattern::Or(alternatives)) => alternatives
            .iter()
            .all(|alternative| pattern_covers(previous, alternative)),

        // Primitive literal patterns.
        (MatchPattern::Int(a), MatchPattern::Int(b)) => a == b,
        (MatchPattern::Float(a), MatchPattern::Float(b)) => a == b,
        (MatchPattern::Bool(a), MatchPattern::Bool(b)) => a == b,
        (MatchPattern::Char(a), MatchPattern::Char(b)) => a == b,
        (MatchPattern::String(a), MatchPattern::String(b)) => a == b,

        // Enum constructors: the variant must match, and every payload
        // position must be covered recursively.
        (
            MatchPattern::EnumVariant {
                enum_name: previous_enum,
                variant: previous_variant,
                payload: previous_payload,
            },
            MatchPattern::EnumVariant {
                enum_name: candidate_enum,
                variant: candidate_variant,
                payload: candidate_payload,
            },
        ) => {
            previous_enum == candidate_enum
                && previous_variant == candidate_variant
                && previous_payload.len() == candidate_payload.len()
                && previous_payload
                    .iter()
                    .zip(candidate_payload.iter())
                    .all(|(previous, candidate)| pattern_covers(previous, candidate))
        }

        // Range patterns: recognize identical ranges without comparing spans.
        (
            MatchPattern::Range {
                start: previous_start,
                end: previous_end,
                inclusive: previous_inclusive,
            },
            MatchPattern::Range {
                start: candidate_start,
                end: candidate_end,
                inclusive: candidate_inclusive,
            },
        ) => {
            previous_inclusive == candidate_inclusive
                && pattern_covers(previous_start, candidate_start)
                && pattern_covers(previous_end, candidate_end)
        }

        // Different pattern kinds do not cover one another.
        _ => false,
    }
}

impl Analyzer {
    /// Determine whether a pattern matches every value of its expected type.
    pub(super) fn is_irrefutable_pattern(pattern: &SpannedMatchPattern) -> bool {
        match &pattern.node {
            MatchPattern::Binding(_) | MatchPattern::Wildcard => true,

            MatchPattern::Or(patterns) => patterns.iter().any(Self::is_irrefutable_pattern),

            _ => false,
        }
    }

    /// Determine whether a candidate pattern can match at least one value
    /// not already covered by previous unguarded patterns.
    pub(super) fn is_pattern_useful(
        &self,
        previous_patterns: &[SpannedMatchPattern],
        candidate: &SpannedMatchPattern,
        expected_type: &Type,
    ) -> SemanticResult<bool> {
        // Expand previous OR patterns.
        let mut previous = Vec::new();

        fn expand_pattern(pattern: &SpannedMatchPattern, output: &mut Vec<SpannedMatchPattern>) {
            match &pattern.node {
                MatchPattern::Or(patterns) => {
                    for alternative in patterns {
                        expand_pattern(alternative, output);
                    }
                }

                _ => output.push(pattern.clone()),
            }
        }

        for pattern in previous_patterns {
            expand_pattern(pattern, &mut previous);
        }

        // Each alternative of a candidate OR pattern must be checked.
        if let MatchPattern::Or(alternatives) = &candidate.node {
            for alternative in alternatives {
                if self.is_pattern_useful(&previous, alternative, expected_type)? {
                    return Ok(true);
                }
            }

            return Ok(false);
        }

        // Determine whether a candidate binding is actually a bare
        // unit enum variant.
        let unit_variant_name = match expected_type {
            Type::Enum(enum_name)
            | Type::GenericEnum {
                name: enum_name, ..
            } => {
                let definition = self.enums.get(enum_name);

                match &candidate.node {
                    MatchPattern::Binding(name) => definition
                        .and_then(|definition| definition.variants.get(name))
                        .filter(|payload| payload.is_empty())
                        .map(|_| name.clone()),

                    _ => None,
                }
            }

            _ => None,
        };

        // If previous patterns already exhaust the expected type,
        // every candidate is unreachable.
        if !previous.is_empty()
            && self.is_pattern_set_exhaustive(&previous, expected_type, candidate.span)?
        {
            return Ok(false);
        }

        let candidate_is_catch_all = matches!(&candidate.node, MatchPattern::Wildcard)
            || (matches!(&candidate.node, MatchPattern::Binding(_)) && unit_variant_name.is_none());

        if candidate_is_catch_all {
            return Ok(!self.is_pattern_set_exhaustive(
                &previous,
                expected_type,
                candidate.span,
            )?);
        }

        match expected_type {
            Type::Bool => {
                let candidate_value = match &candidate.node {
                    MatchPattern::Bool(value) => *value,
                    _ => return Ok(true),
                };

                let already_covered = previous.iter().any(|pattern| {
                    matches!(
                        &pattern.node,
                        MatchPattern::Bool(value)
                            if *value == candidate_value
                    )
                });

                Ok(!already_covered)
            }

            Type::Enum(enum_name)
            | Type::GenericEnum {
                name: enum_name, ..
            } => {
                let definition = self.enums.get(enum_name).ok_or_else(|| {
                    SemanticError::UnsupportedExpression {
                        expression: format!("Unknown enum '{}'", enum_name),
                        span: candidate.span,
                    }
                })?;

                // Normalize a bare unit variant into an enum constructor.
                let (candidate_variant, candidate_payload) = match &candidate.node {
                    MatchPattern::EnumVariant {
                        enum_name: pattern_enum,
                        variant,
                        payload,
                    } => {
                        if let Some(found_enum) = pattern_enum {
                            if found_enum != enum_name {
                                return Ok(true);
                            }
                        }

                        (variant.clone(), payload.clone())
                    }

                    MatchPattern::Binding(name)
                        if unit_variant_name.as_deref() == Some(name.as_str()) =>
                    {
                        (name.clone(), Vec::new())
                    }

                    _ => return Ok(true),
                };

                let payload_annotations = match definition.variants.get(&candidate_variant) {
                    Some(payload) => payload,
                    None => return Ok(true),
                };

                if candidate_payload.len() != payload_annotations.len() {
                    // Pattern validation reports payload arity errors.
                    return Ok(true);
                }

                let generic_arguments = match expected_type {
                    Type::GenericEnum { arguments, .. } => arguments.as_slice(),
                    _ => &[],
                };

                if generic_arguments.len() != definition.type_parameters.len() {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: format!(
                            "Incorrect generic argument count for enum '{}'",
                            enum_name
                        ),
                        span: candidate.span,
                    });
                }

                let parameters: HashMap<String, Type> = definition
                    .type_parameters
                    .iter()
                    .cloned()
                    .zip(generic_arguments.iter().cloned())
                    .collect();

                let payload_types = payload_annotations
                    .iter()
                    .map(|annotation| {
                        self.annotation_to_type_with_parameters(annotation, &parameters)
                    })
                    .collect::<SemanticResult<Vec<_>>>()?;

                // Specialize previous patterns to the candidate variant.
                let mut specialized_previous: Vec<Vec<SpannedMatchPattern>> = Vec::new();

                for pattern in &previous {
                    match &pattern.node {
                        MatchPattern::Wildcard => {
                            specialized_previous.push(
                                (0..payload_annotations.len())
                                    .map(|_| Spanned::new(MatchPattern::Wildcard, pattern.span))
                                    .collect(),
                            );
                        }

                        MatchPattern::Binding(name) => {
                            let is_unit_variant = definition
                                .variants
                                .get(name)
                                .is_some_and(|payload| payload.is_empty());

                            if is_unit_variant {
                                if name == &candidate_variant && payload_annotations.is_empty() {
                                    specialized_previous.push(Vec::new());
                                }
                            } else {
                                specialized_previous.push(
                                    (0..payload_annotations.len())
                                        .map(|_| Spanned::new(MatchPattern::Wildcard, pattern.span))
                                        .collect(),
                                );
                            }
                        }

                        MatchPattern::EnumVariant {
                            enum_name: previous_enum,
                            variant,
                            payload,
                        } => {
                            if variant != &candidate_variant {
                                continue;
                            }

                            if let Some(found_enum) = previous_enum {
                                if found_enum != enum_name {
                                    continue;
                                }
                            }

                            if payload.len() == payload_annotations.len() {
                                specialized_previous.push(payload.clone());
                            }
                        }

                        _ => {}
                    }
                }

                // A unit variant has no payload.
                if payload_types.is_empty() {
                    return Ok(specialized_previous.is_empty());
                }

                // Recursively check a single payload.
                if payload_types.len() == 1 {
                    let nested_previous: Vec<SpannedMatchPattern> = specialized_previous
                        .into_iter()
                        .filter_map(|patterns| patterns.into_iter().next())
                        .collect();

                    return self.is_pattern_useful(
                        &nested_previous,
                        &candidate_payload[0],
                        &payload_types[0],
                    );
                }

                // For multiple payloads, check whether a previous constructor
                // structurally covers every component of this candidate.
                //
                // This deliberately ignores source spans. For example:
                //
                //     User(7, _)
                //     User(7, "Ada")
                //
                // The first pattern covers the second, even though their
                // individual AST nodes have different source spans.
                let already_covered = specialized_previous.iter().any(|previous_payload| {
                    previous_payload.len() == candidate_payload.len()
                        && previous_payload
                            .iter()
                            .zip(candidate_payload.iter())
                            .all(|(previous, candidate)| pattern_covers(previous, candidate))
                });

                Ok(!already_covered)
            }

            _ => {
                let already_covered = previous.iter().any(|pattern| {
                    pattern.node == candidate.node || Self::is_irrefutable_pattern(pattern)
                });

                Ok(!already_covered)
            }
        }
    }

    /// Determine whether a collection of patterns exhaustively covers a type.
    pub(super) fn is_pattern_set_exhaustive(
        &self,
        patterns: &[SpannedMatchPattern],
        expected_type: &Type,
        span: SourceSpan,
    ) -> SemanticResult<bool> {
        let mut expanded = Vec::new();

        fn expand_pattern(pattern: &SpannedMatchPattern, output: &mut Vec<SpannedMatchPattern>) {
            match &pattern.node {
                MatchPattern::Or(patterns) => {
                    for alternative in patterns {
                        expand_pattern(alternative, output);
                    }
                }

                _ => output.push(pattern.clone()),
            }
        }

        for pattern in patterns {
            expand_pattern(pattern, &mut expanded);
        }

        // A wildcard covers every value.
        if expanded
            .iter()
            .any(|pattern| matches!(&pattern.node, MatchPattern::Wildcard))
        {
            return Ok(true);
        }

        match expected_type {
            Type::Bool => {
                let has_true = expanded
                    .iter()
                    .any(|pattern| matches!(&pattern.node, MatchPattern::Bool(true)));

                let has_false = expanded
                    .iter()
                    .any(|pattern| matches!(&pattern.node, MatchPattern::Bool(false)));

                Ok(has_true && has_false)
            }

            Type::Enum(enum_name)
            | Type::GenericEnum {
                name: enum_name, ..
            } => {
                let definition = self.enums.get(enum_name).ok_or_else(|| {
                    SemanticError::UnsupportedExpression {
                        expression: format!("Unknown enum '{}'", enum_name),
                        span: span,
                    }
                })?;

                let generic_arguments = match expected_type {
                    Type::GenericEnum { arguments, .. } => arguments.as_slice(),
                    _ => &[],
                };

                if generic_arguments.len() != definition.type_parameters.len() {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: format!(
                            "Incorrect generic argument count for enum '{}'",
                            enum_name
                        ),
                        span: span,
                    });
                }

                let parameters: HashMap<String, Type> = definition
                    .type_parameters
                    .iter()
                    .cloned()
                    .zip(generic_arguments.iter().cloned())
                    .collect();

                for (variant_name, payload_annotations) in &definition.variants {
                    let mut specialized_patterns: Vec<Vec<SpannedMatchPattern>> = Vec::new();

                    for pattern in &expanded {
                        match &pattern.node {
                            MatchPattern::Wildcard => {
                                specialized_patterns.push(
                                    (0..payload_annotations.len())
                                        .map(|_| Spanned::new(MatchPattern::Wildcard, pattern.span))
                                        .collect(),
                                );
                            }

                            MatchPattern::Binding(name) => {
                                let is_unit_variant = definition
                                    .variants
                                    .get(name)
                                    .is_some_and(|payload| payload.is_empty());

                                if is_unit_variant {
                                    if name == variant_name && payload_annotations.is_empty() {
                                        specialized_patterns.push(Vec::new());
                                    }
                                } else {
                                    specialized_patterns.push(
                                        (0..payload_annotations.len())
                                            .map(|_| {
                                                Spanned::new(MatchPattern::Wildcard, pattern.span)
                                            })
                                            .collect(),
                                    );
                                }
                            }

                            MatchPattern::EnumVariant {
                                enum_name: pattern_enum,
                                variant,
                                payload,
                            } => {
                                if variant != variant_name {
                                    continue;
                                }

                                if let Some(found_enum) = pattern_enum {
                                    if found_enum != enum_name {
                                        continue;
                                    }
                                }

                                if payload.len() == payload_annotations.len() {
                                    specialized_patterns.push(payload.clone());
                                }
                            }

                            _ => {}
                        }
                    }

                    if specialized_patterns.is_empty() {
                        return Ok(false);
                    }

                    let payload_types = payload_annotations
                        .iter()
                        .map(|annotation| {
                            self.annotation_to_type_with_parameters(annotation, &parameters)
                        })
                        .collect::<SemanticResult<Vec<_>>>()?;

                    if payload_types.is_empty() {
                        continue;
                    }

                    if payload_types.len() == 1 {
                        let nested_patterns: Vec<SpannedMatchPattern> = specialized_patterns
                            .into_iter()
                            .filter_map(|patterns| patterns.into_iter().next())
                            .collect();

                        if !self.is_pattern_set_exhaustive(
                            &nested_patterns,
                            &payload_types[0],
                            span,
                        )? {
                            return Ok(false);
                        }
                    } else {
                        let all_payloads_irrefutable = specialized_patterns
                            .iter()
                            .any(|patterns| patterns.iter().all(Self::is_irrefutable_pattern));

                        if !all_payloads_irrefutable {
                            return Ok(false);
                        }
                    }
                }

                Ok(true)
            }

            _ => Ok(expanded.iter().any(Self::is_irrefutable_pattern)),
        }
    }

    /// Validate a match pattern and collect the types of its bindings.
    pub(super) fn validate_match_pattern(
        &self,
        pattern: &SpannedMatchPattern,
        expected_type: &Type,
        bindings: &mut HashMap<String, Type>,
    ) -> SemanticResult<Option<Type>> {
        let span = pattern.span;

        match &pattern.node {
            MatchPattern::Int(_) => Ok(Some(Type::Int)),

            MatchPattern::Float(value) => {
                if !value.is_finite() {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: "Match patterns must contain finite floating-point values"
                            .into(),
                        span,
                    });
                }

                Ok(Some(Type::Float))
            }

            MatchPattern::Bool(_) => Ok(Some(Type::Bool)),

            MatchPattern::Char(_) => Ok(Some(Type::Char)),

            MatchPattern::String(_) => Ok(Some(Type::String)),

            MatchPattern::Binding(name) => {
                let is_unit_enum_variant = match expected_type {
                    Type::Enum(enum_name)
                    | Type::GenericEnum {
                        name: enum_name, ..
                    } => self
                        .enums
                        .get(enum_name)
                        .and_then(|definition| definition.variants.get(name))
                        .is_some_and(|payload| payload.is_empty()),

                    _ => false,
                };

                if is_unit_enum_variant {
                    return Ok(Some(expected_type.clone()));
                }

                if bindings.contains_key(name) {
                    return Err(SemanticError::DuplicateVariable {
                        name: name.clone(),
                        span,
                    });
                }

                if matches!(expected_type, Type::Void | Type::Unknown) {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: format!("Cannot infer the type of match binding '{}'", name),
                        span,
                    });
                }

                bindings.insert(name.clone(), expected_type.clone());

                Ok(None)
            }

            MatchPattern::Wildcard => Ok(None),

            MatchPattern::Or(patterns) => {
                if patterns.is_empty() {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: "OR pattern requires at least one alternative".into(),
                        span,
                    });
                }

                let mut common_type: Option<Type> = None;
                let mut common_bindings: Option<HashMap<String, Type>> = None;
                let mut seen: Vec<SpannedMatchPattern> = Vec::new();

                for alternative in patterns {
                    if matches!(
                        &alternative.node,
                        MatchPattern::Wildcard | MatchPattern::Or(_)
                    ) {
                        return Err(SemanticError::UnsupportedExpression {
                            expression:
                                "Wildcard and nested OR patterns are not supported inside OR alternatives"
                                    .into(),
                            span: alternative.span,
                        });
                    }

                    if seen
                        .iter()
                        .any(|previous| previous.node == alternative.node)
                    {
                        return Err(SemanticError::UnsupportedExpression {
                            expression: format!(
                                "Duplicate alternative in OR pattern: {:?}",
                                alternative.node
                            ),
                            span: alternative.span,
                        });
                    }

                    seen.push(alternative.clone());

                    let mut alternative_bindings = HashMap::new();

                    let alternative_type = self.validate_match_pattern(
                        alternative,
                        expected_type,
                        &mut alternative_bindings,
                    )?;

                    if let Some(found_type) = alternative_type {
                        if let Some(expected) = &common_type {
                            Self::check_type_compatibility(
                                expected,
                                &found_type,
                                alternative.span,
                            )?;
                        } else {
                            common_type = Some(found_type);
                        }
                    }

                    match &common_bindings {
                        None => {
                            common_bindings = Some(alternative_bindings);
                        }

                        Some(expected_bindings) => {
                            if *expected_bindings != alternative_bindings {
                                return Err(
                                    SemanticError::UnsupportedExpression {
                                        expression:
                                            "Every OR-pattern alternative must bind the same variable names with compatible types"
                                                .into(),
                                        span: alternative.span,
                                    },
                                );
                            }
                        }
                    }
                }

                if let Some(alternative_bindings) = common_bindings {
                    for (name, ty) in alternative_bindings {
                        if bindings.contains_key(&name) {
                            return Err(SemanticError::DuplicateVariable { name, span });
                        }

                        bindings.insert(name, ty);
                    }
                }

                Ok(common_type)
            }

            MatchPattern::Range {
                start,
                end,
                inclusive: _,
            } => {
                let (range_type, is_reversed) = match (&start.node, &end.node) {
                    (MatchPattern::Int(start), MatchPattern::Int(end)) => (Type::Int, start > end),

                    (MatchPattern::Float(start), MatchPattern::Float(end)) => {
                        if !start.is_finite() || !end.is_finite() {
                            return Err(SemanticError::UnsupportedExpression {
                                expression: "Range boundaries must be finite".into(),
                                span,
                            });
                        }

                        (Type::Float, start > end)
                    }

                    (MatchPattern::Int(_), MatchPattern::Float(_))
                    | (MatchPattern::Float(_), MatchPattern::Int(_)) => {
                        return Err(SemanticError::UnsupportedExpression {
                            expression: "Range boundaries must have the same numeric type".into(),
                            span,
                        });
                    }

                    _ => {
                        return Err(SemanticError::UnsupportedExpression {
                            expression:
                                "Range boundaries must be integer or floating-point literals".into(),
                            span,
                        });
                    }
                };

                if is_reversed {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: "Range start cannot be greater than its end".into(),
                        span,
                    });
                }

                Ok(Some(range_type))
            }

            MatchPattern::EnumVariant {
                enum_name,
                variant,
                payload,
            } => {
                let (expected_enum, generic_arguments) = match expected_type {
                    Type::Enum(name) => (name, Vec::new()),

                    Type::GenericEnum { name, arguments } => (name, arguments.clone()),

                    found => {
                        return Err(SemanticError::UnsupportedExpression {
                            expression: format!(
                                "Enum variant pattern cannot match value of type {:?}",
                                found
                            ),
                            span,
                        });
                    }
                };

                if let Some(found_enum) = enum_name {
                    if found_enum != expected_enum {
                        return Err(SemanticError::UnsupportedExpression {
                            expression: format!(
                                "Expected variant of enum '{}', found '{}.{}'",
                                expected_enum, found_enum, variant
                            ),
                            span,
                        });
                    }
                }

                let definition = self.enums.get(expected_enum).ok_or_else(|| {
                    SemanticError::UnsupportedExpression {
                        expression: format!("Unknown enum '{}'", expected_enum),
                        span,
                    }
                })?;

                if definition.type_parameters.len() != generic_arguments.len() {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: format!(
                            "Enum '{}' expects {} generic type argument(s), found {}",
                            expected_enum,
                            definition.type_parameters.len(),
                            generic_arguments.len()
                        ),
                        span,
                    });
                }

                let expected_payload = definition.variants.get(variant).ok_or_else(|| {
                    SemanticError::UnsupportedExpression {
                        expression: format!(
                            "Enum '{}' has no variant '{}'",
                            expected_enum, variant
                        ),
                        span,
                    }
                })?;

                if payload.len() != expected_payload.len() {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: format!(
                            "Variant '{}.{}' expects {} payload value(s), found {}",
                            expected_enum,
                            variant,
                            expected_payload.len(),
                            payload.len()
                        ),
                        span,
                    });
                }

                let generic_parameters: HashMap<String, Type> = definition
                    .type_parameters
                    .iter()
                    .cloned()
                    .zip(generic_arguments)
                    .collect();

                for (payload_pattern, payload_annotation) in
                    payload.iter().zip(expected_payload.iter())
                {
                    let payload_type = self.annotation_to_type_with_parameters(
                        payload_annotation,
                        &generic_parameters,
                    )?;

                    self.validate_match_pattern(payload_pattern, &payload_type, bindings)?;
                }

                Ok(Some(expected_type.clone()))
            }
        }
    }

    /// Collect literal and range components from a match pattern.
    pub(super) fn collect_match_pattern_components(
        pattern: &SpannedMatchPattern,
        literals: &mut Vec<SpannedMatchPattern>,
        ranges: &mut Vec<SpannedMatchPattern>,
    ) {
        match &pattern.node {
            MatchPattern::Or(patterns) => {
                for alternative in patterns {
                    Self::collect_match_pattern_components(alternative, literals, ranges);
                }
            }

            MatchPattern::Range { .. } => {
                ranges.push(pattern.clone());
            }

            MatchPattern::Wildcard => {}

            _ => {
                literals.push(pattern.clone());
            }
        }
    }

    /// Analyze a complete match expression.
    pub(super) fn analyze_match_expression(
        &mut self,
        value: &SpannedExpression,
        arms: &[SpannedMatchArm],
        span: SourceSpan,
    ) -> SemanticResult<Type> {
        if arms.is_empty() {
            return Err(SemanticError::UnsupportedExpression {
                expression: "Match expression requires at least one arm".to_string(),
                span,
            });
        }

        let value_type = self.analyze_expression(value)?;

        let mut seen_literals: Vec<SpannedMatchPattern> = Vec::new();
        let mut seen_ranges: Vec<SpannedMatchPattern> = Vec::new();

        let mut result_type: Option<Type> = None;

        for (index, spanned_arm) in arms.iter().enumerate() {
            let arm = &spanned_arm.node;

            let previous_patterns: Vec<SpannedMatchPattern> = arms[..index]
                .iter()
                .filter(|previous_arm| previous_arm.node.guard.is_none())
                .map(|previous_arm| previous_arm.node.pattern.clone())
                .collect();

            if !self.is_pattern_useful(&previous_patterns, &arm.pattern, &value_type)? {
                return Err(SemanticError::UnsupportedExpression {
                    expression: format!(
                        "Unreachable match arm at position {}: previous unguarded patterns already cover this pattern",
                        index + 1
                    ),
                    span: spanned_arm.span,
                });
            }

            // Validate the pattern and collect its variable bindings.
            let mut bindings = HashMap::new();

            let pattern_type =
                self.validate_match_pattern(&arm.pattern, &value_type, &mut bindings)?;

            if let Some(pattern_type) = pattern_type {
                if !Self::are_compatible(&value_type, &pattern_type) {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: format!(
                            "Match pattern type mismatch: expected {:?}, found {:?}",
                            value_type, pattern_type
                        ),
                        span: arm.pattern.span,
                    });
                }
            }

            let is_unguarded = arm.guard.is_none();

            if is_unguarded {
                let mut literals = Vec::new();
                let mut ranges = Vec::new();

                Self::collect_match_pattern_components(&arm.pattern, &mut literals, &mut ranges);

                for literal in &literals {
                    if seen_literals
                        .iter()
                        .any(|previous| previous.node == literal.node)
                    {
                        return Err(SemanticError::UnsupportedExpression {
                            expression: format!(
                                "Duplicate or unreachable match pattern: {:?}",
                                literal.node
                            ),
                            span: literal.span,
                        });
                    }
                }

                for range in &ranges {
                    if seen_ranges
                        .iter()
                        .any(|previous| previous.node == range.node)
                    {
                        return Err(SemanticError::UnsupportedExpression {
                            expression: format!("Duplicate match range: {:?}", range.node),
                            span: range.span,
                        });
                    }
                }

                seen_literals.extend(literals);
                seen_ranges.extend(ranges);
            }

            // Each match arm gets its own lexical scope.
            self.scopes.push(HashMap::new());

            let arm_result = (|| {
                for (name, ty) in &bindings {
                    self.declare_local(name, ty.clone(), spanned_arm.span)?;
                }

                if let Some(guard) = &arm.guard {
                    let guard_type = self.analyze_expression(guard)?;

                    if guard_type != Type::Bool {
                        return Err(SemanticError::TypeMismatch {
                            expected: Type::Bool,
                            found: guard_type,
                            span: guard.span,
                        });
                    }
                }

                self.analyze_expression(&arm.expression)
            })();

            // Always remove the arm scope, including when analysis fails.
            self.scopes.pop();

            let arm_type = arm_result?;

            match &result_type {
                None => {
                    result_type = Some(arm_type);
                }

                Some(expected_type) => {
                    Self::check_type_compatibility(expected_type, &arm_type, arm.expression.span)?;
                }
            }
        }

        let unguarded_patterns: Vec<SpannedMatchPattern> = arms
            .iter()
            .filter(|arm| arm.node.guard.is_none())
            .map(|arm| arm.node.pattern.clone())
            .collect();

        let exhaustive = self.is_pattern_set_exhaustive(&unguarded_patterns, &value_type, span)?;

        if !exhaustive {
            return Err(SemanticError::UnsupportedExpression {
                expression: format!(
                    "Non-exhaustive match expression for type {:?}: add an unguarded wildcard (_) arm to cover remaining values",
                    value_type
                ),
                span,
            });
        }

        result_type.ok_or_else(|| SemanticError::UnsupportedExpression {
            expression: "Match expression has no result type".to_string(),
            span,
        })
    }
}
