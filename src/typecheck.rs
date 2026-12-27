use crate::ast::model::{ComparisonOperator, Expr, Operator, Prefix, Stmt, Type, TypedExpr};

use std::{collections::{HashMap, HashSet}, error::Error, fmt};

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
    match (&t1, &t2) {
        (Type::Int, Type::Int) => Ok(Type::Int),
        (Type::Bool, Type::Bool) => Ok(Type::Bool),
        (Type::Void, Type::Void) => Ok(Type::Void),
        (Type::Class(left), Type::Class(right)) if left == right => Ok(Type::Class(left.clone())),
        (Type::Unknown, t) | (t, Type::Unknown) => Ok((*t).clone()), // If one type is unknown, we can unify it with the other type
        _ => Err(TypeCheckError::mismatch(t1, t2)),
    }
}

pub fn typecheck(ast: &mut [Stmt]) -> Result<(), TypeCheckError> {
    TypeChecker::new().visit_program(ast)
}

struct TypeChecker {
    symbols: SymbolTable,
    classes: HashSet<String>,
}

impl TypeChecker {
    fn new() -> Self {
        Self {
            symbols: SymbolTable::new(),
            classes: HashSet::new(),
        }
    }

    fn visit_program(mut self, ast: &mut [Stmt]) -> Result<(), TypeCheckError> {
        for stmt in ast.iter() {
            if let Stmt::ClassDef { name, .. } = stmt {
                self.classes.insert(name.clone());
            }
            if let Stmt::Function {
                name,
                params,
                return_type,
                ..
            } = stmt
            {
                let param_types = params.iter().map(|(_, ty)| ty.clone()).collect();
                self.symbols.insert(
                    name.clone(),
                    Type::Function {
                        param_types,
                        return_type: Box::new(return_type.clone()),
                    },
                );
            }
        }

        for stmt in ast {
            self.visit_statement(stmt, None)?;
        }
        Ok(())
    }

    fn visit_statement(
        &mut self,
        stmt: &mut Stmt,
        expected_return_type: Option<&Type>,
    ) -> Result<(), TypeCheckError> {
        match stmt {
            Stmt::ClassDef { .. } => {}
            Stmt::Function {
                params,
                return_type,
                body,
                ..
            } => {
                let mut local_symbols = self.symbols.clone();
                for (name, ty) in params {
                    local_symbols.insert(name.clone(), ty.clone());
                }
                for stmt in body.iter() {
                    if let Stmt::Function {
                        name,
                        params,
                        return_type,
                        ..
                    } = stmt
                    {
                        let param_types = params.iter().map(|(_, ty)| ty.clone()).collect();
                        local_symbols.insert(
                            name.clone(),
                            Type::Function {
                                param_types,
                                return_type: Box::new(return_type.clone()),
                            },
                        );
                    }
                }

                let mut function_checker = TypeChecker {
                    symbols: local_symbols,
                    classes: self.classes.clone(),
                };
                for stmt in body.iter_mut() {
                    function_checker.visit_statement(stmt, Some(return_type))?;
                }

                if !body.iter().any(|stmt| matches!(stmt, Stmt::Return(_))) {
                    let result = body.iter().rev().find_map(|stmt| match stmt {
                        Stmt::Expr(expr) => Some(expr),
                        Stmt::ClassDef { .. }
                        | Stmt::Function { .. }
                        | Stmt::Delete(_)
                        | Stmt::Return(_) => None,
                    });
                    if let Some(result) = result {
                        check_function_result(result, return_type)?;
                    } else {
                        unify(return_type.clone(), Type::Void)?;
                    }
                }
            }
            Stmt::Return(expr) => {
                self.visit_expr(expr)?;
                if let Some(expected_return_type) = expected_return_type {
                    check_function_result(expr, expected_return_type)?;
                }
            }
            Stmt::Delete(operand) => {
                self.visit_expr(operand)?;
                if !matches!(operand.ty, Type::Class(_)) {
                    return Err(TypeCheckError::new(format!(
                        "delete requires an object pointer, but got {:?}",
                        operand.ty
                    )));
                }
            }
            Stmt::Expr(expr) => self.visit_expr(expr)?,
        }
        Ok(())
    }
}

fn check_function_result(expr: &TypedExpr, expected_type: &Type) -> Result<(), TypeCheckError> {
    if let Expr::Conditional {
        then_branch,
        else_branch,
        ..
    } = &expr.expr
    {
        check_branch_result(then_branch, expected_type)?;
        if let Some(else_branch) = else_branch {
            check_branch_result(else_branch, expected_type)?;
        }
        return Ok(());
    }

    unify(expected_type.clone(), expr.ty.clone()).map(|_| ())
}

fn check_branch_result(
    branch: &[TypedExpr],
    expected_type: &Type,
) -> Result<(), TypeCheckError> {
    match branch.last() {
        Some(result) => check_function_result(result, expected_type),
        None => unify(expected_type.clone(), Type::Int).map(|_| ()),
    }
}

impl TypeChecker {
    fn visit_expr(&mut self, expr: &mut TypedExpr) -> Result<(), TypeCheckError> {
    match &mut expr.expr {
        Expr::Int(_) => expr.ty = Type::Int,
        Expr::Bool(_) => expr.ty = Type::Bool,
        Expr::New { class_name } => {
            if !self.classes.contains(class_name) {
                return Err(TypeCheckError::new(format!("Undefined class: {class_name}")));
            }
            expr.ty = Type::Class(class_name.clone());
        }
        Expr::Variable(name) => {
            if let Some(var_type) = self.symbols.get(name) {
                expr.ty = var_type.clone();
            } else {
                return Err(TypeCheckError::new( format!("Undefined variable: {}", name) ));
            }
        }
        Expr::Assignment { name, value } => {
            let annotation = if expr.ty == Type::Unknown {
                None
            } else {
                Some(expr.ty.clone())
            };
            self.visit_expr(value)?;
            let value_type = match annotation {
                Some(annotation) => unify(annotation, value.ty.clone())?,
                None => value.ty.clone(),
            };
            if let Some(var_type) = self.symbols.get(name) {
                unify(var_type.clone(), value_type.clone())?;
            } else {
                self.symbols.insert(name.clone(), value_type.clone());
            }
            expr.ty = value_type;
        }
        Expr::Unary { prefix, operand } => {
            self.visit_expr(operand)?;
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
            self.visit_expr(left)?;
            self.visit_expr(right)?;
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
            self.visit_expr(left)?;
            self.visit_expr(right)?;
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
            self.visit_expr(condition)?;
            if condition.ty != Type::Bool {
                return Err(TypeCheckError::new( format!("Condition must be a boolean, but got {:?}", condition.ty)));
            }

            for stmt in then_branch.iter_mut() {
                self.visit_expr(stmt)?;
            }

            let then_type = then_branch
                .last()
                .map(|stmt| stmt.ty.clone())
                .unwrap_or(Type::Int);

            let mut result_type = then_type;

            if let Some(else_branch) = else_branch {
                for stmt in else_branch.iter_mut() {
                    self.visit_expr(stmt)?;
                }

                let else_type = else_branch
                    .last()
                    .map(|stmt| stmt.ty.clone())
                    .unwrap_or(Type::Int);

                result_type = unify(result_type, else_type)?;
            }

            expr.ty = result_type;
        }
        Expr::WhileLoop { condition, body } | Expr::DoWhileLoop { condition, body } => {
            self.visit_expr(condition)?;
            if condition.ty != Type::Bool {
                return Err(TypeCheckError::new(format!(
                    "Loop condition must be a boolean, but got {:?}",
                    condition.ty
                )));
            }
            for statement in body {
                self.visit_expr(statement)?;
            }
            expr.ty = Type::Void;
        }
        Expr::Call { function, args } => {
            // Implementation for function calls
            let func_type = self.symbols.get(function).ok_or_else(|| TypeCheckError::new(format!("Undefined function: {}", function)))?.clone();
            if let Type::Function { param_types, return_type } = func_type {
                if args.len() != param_types.len() {
                    return Err(TypeCheckError::new(format!("Function {} expects {} arguments, but got {}", function, param_types.len(), args.len())));
                }

                // checks each argument against the corresponding parameter type, unify throws error if no match
                for (arg, param_type) in args.iter_mut().zip(param_types.iter()) {
                    self.visit_expr(arg)?;
                    unify(arg.ty.clone(), param_type.clone())?;
                }        
                // parameters match specified types, so we can set the return type of the function call expression
                expr.ty = *return_type.clone();
            } else {
                return Err(TypeCheckError::new(format!("{} is not a function", function)));
            }        
        }
    }        
    Ok(())
}
}

#[cfg(test)]
fn typecheck_stmt(expr: &mut TypedExpr, symbol_table: &mut SymbolTable) -> Result<(), TypeCheckError> {
    let mut checker = TypeChecker {
        symbols: std::mem::take(symbol_table),
        classes: HashSet::new(),
    };
    let result = checker.visit_expr(expr);
    *symbol_table = checker.symbols;
    result
}


#[cfg(test)]
mod tests {
    use super::{typecheck, typecheck_stmt, unify, SymbolTable};
    use crate::ast::model::{
        ComparisonOperator, Expr, Operator, Prefix, Stmt, Type, TypedExpr,
    };

    fn typed(expr: Expr) -> TypedExpr {
        TypedExpr::unknown(expr)
    }

    fn statement(expr: Expr) -> Stmt {
        Stmt::Expr(typed(expr))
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
    fn typecheck_stmt_rejects_wrong_function_argument_count() {
        let mut symbols = SymbolTable::new();
        symbols.insert(
            "takes_one".to_owned(),
            Type::Function {
                param_types: vec![Type::Int],
                return_type: Box::new(Type::Int),
            },
        );
        let mut call = typed(Expr::Call {
            function: "takes_one".to_owned(),
            args: Vec::new(),
        });

        let error = typecheck_stmt(&mut call, &mut symbols).unwrap_err();

        assert!(error.to_string().contains("expects 1 arguments, but got 0"));
    }

    #[test]
    fn typecheck_stmt_rejects_wrong_function_argument_type() {
        let mut symbols = SymbolTable::new();
        symbols.insert(
            "takes_int".to_owned(),
            Type::Function {
                param_types: vec![Type::Int],
                return_type: Box::new(Type::Int),
            },
        );
        let mut call = typed(Expr::Call {
            function: "takes_int".to_owned(),
            args: vec![typed(Expr::Bool(true))],
        });

        assert!(typecheck_stmt(&mut call, &mut symbols).is_err());
    }

    #[test]
    fn typecheck_stmt_rejects_undefined_function() {
        let mut symbols = SymbolTable::new();
        let mut call = typed(Expr::Call {
            function: "missing".to_owned(),
            args: Vec::new(),
        });

        let error = typecheck_stmt(&mut call, &mut symbols).unwrap_err();

        assert!(error.to_string().contains("Undefined function: missing"));
    }

    #[test]
    fn typecheck_stmt_rejects_calling_non_function() {
        let mut symbols = SymbolTable::new();
        symbols.insert("value".to_owned(), Type::Int);
        let mut call = typed(Expr::Call {
            function: "value".to_owned(),
            args: Vec::new(),
        });

        let error = typecheck_stmt(&mut call, &mut symbols).unwrap_err();

        assert!(error.to_string().contains("value is not a function"));
    }

    #[test]
    fn typecheck_stmt_sets_loop_types_and_visits_bodies() {
        let mut symbols = SymbolTable::new();
        let mut while_loop = typed(Expr::WhileLoop {
            condition: Box::new(typed(Expr::Bool(true))),
            body: vec![typed(Expr::Int(1))],
        });
        let mut do_while_loop = typed(Expr::DoWhileLoop {
            body: vec![typed(Expr::Int(2))],
            condition: Box::new(typed(Expr::Bool(false))),
        });

        typecheck_stmt(&mut while_loop, &mut symbols).unwrap();
        typecheck_stmt(&mut do_while_loop, &mut symbols).unwrap();

        assert_eq!(while_loop.ty, Type::Void);
        assert_eq!(do_while_loop.ty, Type::Void);
        let Expr::WhileLoop { body, .. } = while_loop.expr else {
            panic!("expected while loop");
        };
        assert_eq!(body[0].ty, Type::Int);
        let Expr::DoWhileLoop { body, .. } = do_while_loop.expr else {
            panic!("expected do-while loop");
        };
        assert_eq!(body[0].ty, Type::Int);
    }

    #[test]
    fn typecheck_stmt_rejects_non_boolean_loop_conditions() {
        let mut symbols = SymbolTable::new();
        let mut loops = [
            typed(Expr::WhileLoop {
                condition: Box::new(typed(Expr::Int(1))),
                body: Vec::new(),
            }),
            typed(Expr::DoWhileLoop {
                body: Vec::new(),
                condition: Box::new(typed(Expr::Int(1))),
            }),
        ];

        for loop_expr in &mut loops {
            assert!(typecheck_stmt(loop_expr, &mut symbols).is_err());
        }
    }

    #[test]
    fn typecheck_registers_mutually_recursive_functions_before_visiting_bodies() {
        let mut ast = vec![
            Stmt::Function {
                name: "first".to_owned(),
                params: Vec::new(),
                return_type: Type::Int,
                body: vec![Stmt::Return(typed(Expr::Call {
                    function: "second".to_owned(),
                    args: Vec::new(),
                }))],
            },
            Stmt::Function {
                name: "second".to_owned(),
                params: Vec::new(),
                return_type: Type::Int,
                body: vec![Stmt::Return(typed(Expr::Call {
                    function: "first".to_owned(),
                    args: Vec::new(),
                }))],
            },
        ];

        typecheck(&mut ast).expect("mutually recursive function signatures should be available");
    }

    #[test]
    fn typecheck_registers_nested_sibling_functions_before_visiting_bodies() {
        let mut ast = vec![Stmt::Function {
            name: "outer".to_owned(),
            params: Vec::new(),
            return_type: Type::Int,
            body: vec![
                Stmt::Function {
                    name: "first".to_owned(),
                    params: Vec::new(),
                    return_type: Type::Int,
                    body: vec![Stmt::Return(typed(Expr::Call {
                        function: "second".to_owned(),
                        args: Vec::new(),
                    }))],
                },
                Stmt::Function {
                    name: "second".to_owned(),
                    params: Vec::new(),
                    return_type: Type::Int,
                    body: vec![Stmt::Return(typed(Expr::Int(2)))],
                },
                Stmt::Return(typed(Expr::Call {
                    function: "first".to_owned(),
                    args: Vec::new(),
                })),
            ],
        }];

        typecheck(&mut ast).expect("nested sibling functions should be visible in their scope");
    }

    #[test]
    fn typecheck_does_not_leak_function_locals_into_global_scope() {
        let mut ast = vec![
            Stmt::Function {
                name: "set_local".to_owned(),
                params: Vec::new(),
                return_type: Type::Int,
                body: vec![statement(Expr::Assignment {
                    name: "local".to_owned(),
                    value: Box::new(typed(Expr::Int(1))),
                })],
            },
            statement(Expr::Variable("local".to_owned())),
        ];

        let error = typecheck(&mut ast).unwrap_err();

        assert!(error.to_string().contains("Undefined variable: local"));
    }

    #[test]
    fn typecheck_rejects_function_return_type_mismatch() {
        let mut ast = vec![Stmt::Function {
            name: "returns_int".to_owned(),
            params: Vec::new(),
            return_type: Type::Int,
            body: vec![Stmt::Return(typed(Expr::Bool(true)))],
        }];

        assert!(typecheck(&mut ast).is_err());
    }

    #[test]
    fn typecheck_accepts_new_and_delete_for_declared_class() {
        let mut ast = vec![
            Stmt::ClassDef {
                name: "Point".to_owned(),
                fields: vec![("x".to_owned(), "int".to_owned())],
            },
            statement(Expr::Assignment {
                name: "point".to_owned(),
                value: Box::new(typed(Expr::New {
                    class_name: "Point".to_owned(),
                })),
            }),
            Stmt::Delete(typed(Expr::Variable("point".to_owned()))),
        ];

        typecheck(&mut ast).expect("declared class allocation and deletion should typecheck");
    }

    #[test]
    fn typecheck_rejects_new_for_undeclared_class() {
        let mut ast = vec![statement(Expr::New {
            class_name: "Missing".to_owned(),
        })];

        let error = typecheck(&mut ast).unwrap_err();

        assert!(error.to_string().contains("Undefined class: Missing"));
    }

    #[test]
    fn typecheck_rejects_deleting_non_object_value() {
        let mut ast = vec![Stmt::Delete(typed(Expr::Int(1)))];

        let error = typecheck(&mut ast).unwrap_err();

        assert!(error
            .to_string()
            .contains("delete requires an object pointer"));
    }

    #[test]
    fn typecheck_accepts_empty_program() {
        let mut ast = Vec::new();

        assert!(typecheck(&mut ast).is_ok());
    }

    #[test]
    fn typecheck_checks_every_expression_in_sequence() {
        let mut ast = vec![
            statement(Expr::Assignment {
                name: "count".to_owned(),
                value: Box::new(typed(Expr::Int(5))),
            }),
            statement(Expr::Variable("count".to_owned())),
        ];

        typecheck(&mut ast).unwrap();

        let Stmt::Expr(first) = &ast[0] else { panic!("expected expression statement") };
        let Stmt::Expr(second) = &ast[1] else { panic!("expected expression statement") };
        assert_eq!(first.ty, Type::Int);
        assert_eq!(second.ty, Type::Int);
    }

    #[test]
    fn typecheck_stops_on_error() {
        let mut ast = vec![
            statement(Expr::Int(1)),
            statement(Expr::Variable("missing".to_owned())),
            statement(Expr::Bool(true)),
        ];

        let error = typecheck(&mut ast).unwrap_err();

        assert!(error.to_string().contains("Undefined variable: missing"));
    }
}