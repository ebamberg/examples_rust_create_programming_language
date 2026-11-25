use crate::ast::{ComparisonOperator, Expr, Operator, Prefix, TypedExpr,Type};

use std::{collections::HashMap, error::Error, fmt};

type SymbolTable = HashMap<String, Type>;

#[derive(Debug)]
pub struct TypeCheckError {
    message: String,
}

impl Error for TypeCheckError {}

impl TypeCheckError {
    fn new(message: String) -> Self {
        TypeCheckError { message }
    }
    fn mismatch(t1: Type, t2: Type) -> Self {
        TypeCheckError { message: format!("Type mismatch: expected {:?} got {:?}", t1, t2) }
    }
}

impl fmt::Display for TypeCheckError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Type check error: {}", self.message)
    }
}

fn unify (t1: Type, t2: Type) -> Result<Type, TypeCheckError> {
    match (t1, t2) {
        (Type::Int, Type::Int) => Ok(Type::Int),
        (Type::Bool, Type::Bool) => Ok(Type::Bool),
        (Type::Unknown, t) | (t, Type::Unknown) => Ok(t), // If one type is unknown, we can unify it with the other type    
        _ => Err(TypeCheckError::mismatch(t1, t2)),
    }
}

pub fn typecheck(ast: &mut Vec<TypedExpr>) -> Result<(), TypeCheckError> {
    let mut symbol_table = SymbolTable::new();

    for expr in ast.iter_mut() {
        typecheck_stmt(expr, &mut symbol_table)?;
    }
    Ok(())
}

fn typecheck_stmt(expr: &mut TypedExpr, symbol_table: &mut SymbolTable) -> Result<(), TypeCheckError> {
    match &mut expr.expr {
        Expr::Int(_) => expr.ty = Type::Int,
        Expr::Bool(_) => expr.ty = Type::Bool,
        Expr::Variable(name) => {
            if let Some(var_type) = symbol_table.get(name) {
                expr.ty = var_type.clone();
            } else {
                return Err(TypeCheckError::new( format!("Undefined variable: {}", name) ));
            }
        }
        Expr::Assignment { name, value } => {
            typecheck_stmt(value, symbol_table)?;
            let value_type = value.ty.clone();
            if let Some(var_type) = symbol_table.get(name) {
                unify(var_type.clone(), value_type.clone())?;
            } else {
                symbol_table.insert(name.clone(), value_type.clone());
            }
            expr.ty = value_type;
        }
        Expr::Unary { prefix, operand } => {
            typecheck_stmt(operand, symbol_table)?;
            match prefix {  
                Prefix::Plus | Prefix::Minus => {
                    if operand.ty != Type::Int {
                        return Err(TypeCheckError::new( format!("Negate requires an integer, but got {:?}", operand.ty)));
                    }
                    expr.ty = Type::Int;
                }
                Prefix::Not => {
                    if operand.ty != Type::Bool {
                        return Err(TypeCheckError::new( format!("'Not' requires a boolean, but got {:?}", operand.ty)));
                    }
                    expr.ty = Type::Bool;
                }
            }       
        }
        Expr::Binary { operator, left, right } => {
            typecheck_stmt(left, symbol_table)?;
            typecheck_stmt(right, symbol_table)?;
            match operator {
                Operator::Plus | Operator::Minus | Operator::Multiply | Operator::Divide => {
                    if left.ty != Type::Int || right.ty != Type::Int {
                        return Err(TypeCheckError::new( format!("Arithmetic operations require integers, but got {:?} and {:?}", left.ty, right.ty)));
                    }
                    expr.ty = Type::Int;
                }
            }
        }
        Expr::Comparison { operator, left, right } => {
            typecheck_stmt(left, symbol_table)?;
            typecheck_stmt(right, symbol_table)?;
            match operator {
                ComparisonOperator::LessThan | ComparisonOperator::LessThanOrEqual |
                ComparisonOperator::GreaterThan | ComparisonOperator::GreaterThanOrEqual |
                ComparisonOperator::Equal | ComparisonOperator::NotEqual => {
                    if left.ty != right.ty {
                        return Err(TypeCheckError::new( format!("Comparison requires operands of the same type, but got {:?} and {:?}", left.ty, right.ty)));
                    }
                    expr.ty = Type::Bool;       
                }
            }
        }
        Expr::Conditional { condition, then_branch, else_branch }  => {
            typecheck_stmt(condition, symbol_table)?;
            if condition.ty != Type::Bool {
                return Err(TypeCheckError::new( format!("Condition must be a boolean, but got {:?}", condition.ty)));
            }

            for stmt in then_branch.iter_mut() {
                typecheck_stmt(stmt, symbol_table)?;
            }

            let then_type = then_branch
                .last()
                .map(|stmt| stmt.ty)
                .unwrap_or(Type::Int);

            let mut result_type = then_type;

            if let Some(else_branch) = else_branch {
                for stmt in else_branch.iter_mut() {
                    typecheck_stmt(stmt, symbol_table)?;
                }

                let else_type = else_branch
                    .last()
                    .map(|stmt| stmt.ty)
                    .unwrap_or(Type::Int);

                result_type = unify(result_type, else_type)?;
            }

            expr.ty = result_type;
        }
    }
    Ok(())
}


#[cfg(test)]
mod tests {
    use super::{typecheck, typecheck_stmt, unify, SymbolTable};
    use crate::ast::{
        ComparisonOperator, Expr, Operator, Prefix, Type, TypedExpr,
    };

    fn typed(expr: Expr) -> TypedExpr {
        TypedExpr::unknown(expr)
    }

    #[test]
    fn unify_int_with_int() {
        assert!(matches!(unify(Type::Int, Type::Int), Ok(Type::Int)));
    }

    #[test]
    fn unify_bool_with_bool() {
        assert!(matches!(unify(Type::Bool, Type::Bool), Ok(Type::Bool)));
    }

    #[test]
    fn unify_unknown_with_int() {
        assert!(matches!(unify(Type::Unknown, Type::Int), Ok(Type::Int)));
        assert!(matches!(unify(Type::Int, Type::Unknown), Ok(Type::Int)));
    }

    #[test]
    fn unify_unknown_with_bool() {
        assert!(matches!(unify(Type::Unknown, Type::Bool), Ok(Type::Bool)));
        assert!(matches!(unify(Type::Bool, Type::Unknown), Ok(Type::Bool)));
    }

    #[test]
    fn unify_unknown_with_unknown() {
        assert!(matches!(
            unify(Type::Unknown, Type::Unknown),
            Ok(Type::Unknown)
        ));
    }

    #[test]
    fn unify_int_with_bool_fails() {
        assert!(unify(Type::Int, Type::Bool).is_err());
        assert!(unify(Type::Bool, Type::Int).is_err());
    }

    #[test]
    fn typecheck_stmt_sets_literal_types() {
        let mut symbols = SymbolTable::new();
        let mut integer = typed(Expr::Int(42));
        let mut boolean = typed(Expr::Bool(true));

        typecheck_stmt(&mut integer, &mut symbols).unwrap();
        typecheck_stmt(&mut boolean, &mut symbols).unwrap();

        assert_eq!(integer.ty, Type::Int);
        assert_eq!(boolean.ty, Type::Bool);
    }

    #[test]
    fn typecheck_stmt_resolves_declared_variable() {
        let mut symbols = SymbolTable::new();
        symbols.insert("count".to_owned(), Type::Int);
        let mut variable = typed(Expr::Variable("count".to_owned()));

        typecheck_stmt(&mut variable, &mut symbols).unwrap();

        assert_eq!(variable.ty, Type::Int);
    }

    #[test]
    fn typecheck_stmt_rejects_undefined_variable() {
        let mut symbols = SymbolTable::new();
        let mut variable = typed(Expr::Variable("missing".to_owned()));

        let error = typecheck_stmt(&mut variable, &mut symbols).unwrap_err();

        assert!(error.to_string().contains("Undefined variable: missing"));
    }

    #[test]
    fn typecheck_stmt_records_assignment_type() {
        let mut symbols = SymbolTable::new();
        let mut assignment = typed(Expr::Assignment {
            name: "count".to_owned(),
            value: Box::new(typed(Expr::Int(7))),
        });

        typecheck_stmt(&mut assignment, &mut symbols).unwrap();

        assert_eq!(assignment.ty, Type::Int);
        assert_eq!(symbols.get("count"), Some(&Type::Int));
    }

    #[test]
    fn typecheck_stmt_rejects_reassignment_with_different_type() {
        let mut symbols = SymbolTable::new();
        symbols.insert("value".to_owned(), Type::Int);
        let mut assignment = typed(Expr::Assignment {
            name: "value".to_owned(),
            value: Box::new(typed(Expr::Bool(true))),
        });

        assert!(typecheck_stmt(&mut assignment, &mut symbols).is_err());
    }

    #[test]
    fn typecheck_stmt_sets_unary_types() {
        let mut symbols = SymbolTable::new();
        let mut negative = typed(Expr::Unary {
            prefix: Prefix::Minus,
            operand: Box::new(typed(Expr::Int(3))),
        });
        let mut negated = typed(Expr::Unary {
            prefix: Prefix::Not,
            operand: Box::new(typed(Expr::Bool(false))),
        });

        typecheck_stmt(&mut negative, &mut symbols).unwrap();
        typecheck_stmt(&mut negated, &mut symbols).unwrap();

        assert_eq!(negative.ty, Type::Int);
        assert_eq!(negated.ty, Type::Bool);
    }

    #[test]
    fn typecheck_stmt_rejects_invalid_unary_operands() {
        let mut symbols = SymbolTable::new();
        let mut negative = typed(Expr::Unary {
            prefix: Prefix::Minus,
            operand: Box::new(typed(Expr::Bool(true))),
        });
        let mut negated = typed(Expr::Unary {
            prefix: Prefix::Not,
            operand: Box::new(typed(Expr::Int(1))),
        });

        assert!(typecheck_stmt(&mut negative, &mut symbols).is_err());
        assert!(typecheck_stmt(&mut negated, &mut symbols).is_err());
    }

    #[test]
    fn typecheck_stmt_sets_binary_and_comparison_types() {
        let mut symbols = SymbolTable::new();
        let mut arithmetic = typed(Expr::Binary {
            operator: Operator::Plus,
            left: Box::new(typed(Expr::Int(2))),
            right: Box::new(typed(Expr::Int(3))),
        });
        let mut comparison = typed(Expr::Comparison {
            operator: ComparisonOperator::LessThan,
            left: Box::new(typed(Expr::Int(2))),
            right: Box::new(typed(Expr::Int(3))),
        });

        typecheck_stmt(&mut arithmetic, &mut symbols).unwrap();
        typecheck_stmt(&mut comparison, &mut symbols).unwrap();

        assert_eq!(arithmetic.ty, Type::Int);
        assert_eq!(comparison.ty, Type::Bool);
    }

    #[test]
    fn typecheck_stmt_rejects_mixed_arithmetic_and_comparison() {
        let mut symbols = SymbolTable::new();
        let mut arithmetic = typed(Expr::Binary {
            operator: Operator::Multiply,
            left: Box::new(typed(Expr::Int(2))),
            right: Box::new(typed(Expr::Bool(true))),
        });
        let mut comparison = typed(Expr::Comparison {
            operator: ComparisonOperator::Equal,
            left: Box::new(typed(Expr::Int(2))),
            right: Box::new(typed(Expr::Bool(true))),
        });

        assert!(typecheck_stmt(&mut arithmetic, &mut symbols).is_err());
        assert!(typecheck_stmt(&mut comparison, &mut symbols).is_err());
    }

    #[test]
    fn typecheck_stmt_accepts_boolean_condition() {
        let mut symbols = SymbolTable::new();
        let mut conditional = typed(Expr::Conditional {
            condition: Box::new(typed(Expr::Bool(true))),
            then_branch: vec![typed(Expr::Int(1))],
            else_branch: Some(vec![typed(Expr::Int(2))]),
        });

        typecheck_stmt(&mut conditional, &mut symbols).unwrap();

        if let Expr::Conditional { then_branch, else_branch, .. } = &conditional.expr {
            assert_eq!(then_branch[0].ty, Type::Int);
            assert_eq!(else_branch.as_ref().unwrap()[0].ty, Type::Int);
        } else {
            panic!("expected conditional expression");
        }
        assert_eq!(conditional.ty, Type::Int);
    }

    #[test]
    fn typecheck_stmt_rejects_mismatched_conditional_branches() {
        let mut symbols = SymbolTable::new();
        let mut conditional = typed(Expr::Conditional {
            condition: Box::new(typed(Expr::Bool(true))),
            then_branch: vec![typed(Expr::Int(1))],
            else_branch: Some(vec![typed(Expr::Bool(false))]),
        });

        assert!(typecheck_stmt(&mut conditional, &mut symbols).is_err());
    }

    #[test]
    fn typecheck_stmt_infers_conditional_without_else_from_then_branch() {
        let mut symbols = SymbolTable::new();
        let mut conditional = typed(Expr::Conditional {
            condition: Box::new(typed(Expr::Bool(true))),
            then_branch: vec![typed(Expr::Bool(true))],
            else_branch: None,
        });

        typecheck_stmt(&mut conditional, &mut symbols).unwrap();

        assert_eq!(conditional.ty, Type::Bool);
    }

    #[test]
    fn typecheck_accepts_empty_program() {
        let mut ast = Vec::new();

        assert!(typecheck(&mut ast).is_ok());
    }

    #[test]
    fn typecheck_checks_every_expression_in_sequence() {
        let mut ast = vec![
            typed(Expr::Assignment {
                name: "count".to_owned(),
                value: Box::new(typed(Expr::Int(5))),
            }),
            typed(Expr::Variable("count".to_owned())),
        ];

        typecheck(&mut ast).unwrap();

        assert_eq!(ast[0].ty, Type::Int);
        assert_eq!(ast[1].ty, Type::Int);
    }

    #[test]
    fn typecheck_stops_on_error() {
        let mut ast = vec![
            typed(Expr::Int(1)),
            typed(Expr::Variable("missing".to_owned())),
            typed(Expr::Bool(true)),
        ];

        let error = typecheck(&mut ast).unwrap_err();

        assert!(error.to_string().contains("Undefined variable: missing"));
    }
}