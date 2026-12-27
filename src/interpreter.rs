use crate::ast::model::{ComparisonOperator, Expr, Operator, Prefix, Stmt, TypedExpr, Type};
use std::collections::HashMap;

#[derive(Clone, Copy)]
struct FunctionDefinition<'program> {
    params: &'program [(String, Type)],
    body: &'program [Stmt],
}

#[derive(Default)]
pub struct Scope<'program> {
    variables: HashMap<String, i32>,
    functions: HashMap<String, FunctionDefinition<'program>>,
}


pub fn interpret(program: &[Stmt]) {
    for result in eval_program(program) {
        println!("Result: {result}");
    }
}

pub fn eval_program(program: &[Stmt]) -> Vec<i32> {
    let mut global_scope = Scope::default();
    register_functions(program, &mut global_scope);
    eval_global_statements(program, &mut global_scope)
}

fn register_functions<'program>(program: &'program [Stmt], scope: &mut Scope<'program>) {
    for stmt in program {
        if let Stmt::Function { name, params, body, .. } = stmt {
            scope.functions.insert(name.clone(), FunctionDefinition { params, body });
        }
    }
}

fn eval_global_statements<'program>(
    statements: &[Stmt],
    scope: &mut Scope<'program>,
) -> Vec<i32> {
    let mut results = Vec::new();
    for stmt in statements {
        match stmt {
            Stmt::Expr(expression) => results.push(eval_expressions(expression, scope)),
            Stmt::ClassDef { .. } | Stmt::Function { .. } => {}
            Stmt::Return(_) => panic!("return used outside a function"),
        }
    }
    results
}

fn eval_function_body<'program>(body: &'program [Stmt], scope: &mut Scope<'program>) -> i32 {
    register_functions(body, scope);
    let mut result = 0;
    for stmt in body {
        match stmt {
            Stmt::Expr(expression) => result = eval_expressions(expression, scope),
            Stmt::Return(expression) => return eval_expressions(expression, scope),
            Stmt::ClassDef { .. } | Stmt::Function { .. } => {}
        }
    }
    result
}

pub fn eval_expressions<'program>(node: &TypedExpr, scope: &mut Scope<'program>) -> i32 {
    match &node.expr {
        Expr::Int(value) => *value,
        Expr::Bool(value) => i32::from(*value),
        Expr::Variable(name) => *scope
            .variables
            .get(name)
            .unwrap_or_else(|| panic!("Undefined variable: {name}")),
        Expr::Assignment { name, value } => {
            let result = eval_expressions(value, scope);
            scope.variables.insert(name.clone(), result);
            result
        }
        Expr::Unary { prefix, operand } => {
            let value = eval_expressions(operand, scope);
            match prefix {
                Prefix::Plus => value,
                Prefix::Minus => -value,
                Prefix::Not => i32::from(value == 0),
            }
        }
        Expr::Binary { operator, left, right } => {
            let left_value = eval_expressions(left, scope);
            let right_value = eval_expressions(right, scope);
            match operator {
                Operator::Plus => left_value + right_value,
                Operator::Minus => left_value - right_value,
                Operator::Divide => left_value / right_value,
                Operator::Multiply => left_value * right_value,
            }
        }
        Expr::Comparison { operator, left, right } => {
            let left_value = eval_expressions(left, scope);
            let right_value = eval_expressions(right, scope);
            i32::from(match operator {
                ComparisonOperator::LessThan => left_value < right_value,
                ComparisonOperator::LessThanOrEqual => left_value <= right_value,
                ComparisonOperator::GreaterThan => left_value > right_value,
                ComparisonOperator::GreaterThanOrEqual => left_value >= right_value,
                ComparisonOperator::Equal => left_value == right_value,
                ComparisonOperator::NotEqual => left_value != right_value,
            })
        }
        Expr::Conditional {
            condition,
            then_branch,
            else_branch,
        } => {
            let branch = if eval_expressions(condition, scope) != 0 {
                Some(then_branch)
            } else {
                else_branch.as_ref()
            };
            branch
                .map(|nodes| {
                    nodes
                        .iter()
                        .map(|node| eval_expressions(node, scope))
                        .last()
                        .unwrap_or(0)
                })
                .unwrap_or(0)
        }
        Expr::WhileLoop { condition, body } => {
            while eval_expressions(condition, scope) != 0 {
                for expression in body {
                    eval_expressions(expression, scope);
                }
            }
            0
        }
        Expr::DoWhileLoop { body, condition } => {
            loop {
                for expression in body {
                    eval_expressions(expression, scope);
                }
                if eval_expressions(condition, scope) == 0 {
                    break;
                }
            }
            0
        }
        Expr::Call { function, args } => {
            let function_def = *scope
                .functions
                .get(function)
                .unwrap_or_else(|| panic!("Undefined function: {function}"));
            if args.len() != function_def.params.len() {
                panic!(
                    "Function {function} expects {} arguments, but got {}",
                    function_def.params.len(),
                    args.len()
                );
            }

            let argument_values: Vec<_> = args.iter().map(|arg| eval_expressions(arg, scope)).collect();
            let mut call_scope = Scope {
                variables: scope.variables.clone(),
                functions: scope.functions.clone(),
            };
            for ((name, _), value) in function_def.params.iter().zip(argument_values) {
                call_scope.variables.insert(name.clone(), value);
            }

            eval_function_body(function_def.body, &mut call_scope)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::eval_program;
    use crate::ast::model::{Expr, Operator, Stmt, Type, TypedExpr};

    #[test]
    fn calls_function_with_bound_arguments_and_returns_value() {
        let add_function = Stmt::Function {
            name: "add".to_owned(),
            params: vec![("left".to_owned(), Type::Int), ("right".to_owned(), Type::Int)],
            return_type: Type::Int,
            body: vec![Stmt::Return(TypedExpr::unknown(Expr::Binary {
                operator: Operator::Plus,
                left: Box::new(TypedExpr::unknown(Expr::Variable("left".to_owned()))),
                right: Box::new(TypedExpr::unknown(Expr::Variable("right".to_owned()))),
            })), Stmt::Expr(TypedExpr::unknown(Expr::Int(99)))],
        };
        let call = Stmt::Expr(TypedExpr::unknown(Expr::Call {
            function: "add".to_owned(),
            args: vec![
                TypedExpr::unknown(Expr::Int(5)),
                TypedExpr::unknown(Expr::Int(3)),
            ],
        }));

        assert_eq!(eval_program(&[add_function, call]), [8]);
    }
}
