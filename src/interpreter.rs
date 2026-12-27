use crate::ast::model::{ComparisonOperator, Expr, Operator, Prefix, Stmt, TypedExpr, Type};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

#[derive(Clone)]
enum RuntimeValue {
    Int(i32),
    Object(usize),
}

#[derive(Default)]
struct HeapObject {
    _fields: Vec<RuntimeValue>,
}

#[derive(Clone, Copy)]
struct FunctionDefinition<'program> {
    params: &'program [(String, Type)],
    body: &'program [Stmt],
}

#[derive(Default)]
pub struct Scope<'program> {
    variables: HashMap<String, RuntimeValue>,
    functions: HashMap<String, FunctionDefinition<'program>>,
    classes: HashMap<String, usize>,
    heap: Rc<RefCell<HashMap<usize, Box<HeapObject>>>>,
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
        match stmt {
            Stmt::Function { name, params, body, .. } => {
                scope.functions.insert(name.clone(), FunctionDefinition { params, body });
            }
            Stmt::ClassDef { name, fields } => {
                scope.classes.insert(name.clone(), fields.len());
            }
            _ => {}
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
            Stmt::Expr(expression) => results.push(value_as_result(eval_value(expression, scope))),
            Stmt::Delete(operand) => delete_object(operand, scope),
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
            Stmt::Expr(expression) => result = value_as_result(eval_value(expression, scope)),
            Stmt::Delete(operand) => delete_object(operand, scope),
            Stmt::Return(expression) => return value_as_result(eval_value(expression, scope)),
            Stmt::ClassDef { .. } | Stmt::Function { .. } => {}
        }
    }
    result
}

#[cfg(test)]
pub fn eval_expressions<'program>(node: &TypedExpr, scope: &mut Scope<'program>) -> i32 {
    value_as_result(eval_value(node, scope))
}

fn value_as_result(value: RuntimeValue) -> i32 {
    match value {
        RuntimeValue::Int(value) => value,
        RuntimeValue::Object(_) => 0,
    }
}

fn value_as_int(value: RuntimeValue) -> i32 {
    match value {
        RuntimeValue::Int(value) => value,
        RuntimeValue::Object(_) => panic!("Expected an integer value"),
    }
}

fn delete_object<'program>(operand: &TypedExpr, scope: &mut Scope<'program>) {
    let RuntimeValue::Object(address) = eval_value(operand, scope) else {
        panic!("delete requires an object pointer");
    };
    if address == 0 || scope.heap.borrow_mut().remove(&address).is_none() {
        panic!("delete of null or invalid object pointer");
    }
}

fn eval_value<'program>(node: &TypedExpr, scope: &mut Scope<'program>) -> RuntimeValue {
    match &node.expr {
        Expr::Int(value) => RuntimeValue::Int(*value),
        Expr::Bool(value) => RuntimeValue::Int(i32::from(*value)),
        Expr::Variable(name) => scope
            .variables
            .get(name)
            .cloned()
            .unwrap_or_else(|| panic!("Undefined variable: {name}")),
        Expr::New { class_name } => {
            let field_count = *scope
                .classes
                .get(class_name)
                .unwrap_or_else(|| panic!("Undefined class: {class_name}"));
            let mut object = Box::new(HeapObject {
                _fields: vec![RuntimeValue::Int(0); field_count],
            });
            let address = (&mut *object as *mut HeapObject) as usize;
            scope.heap.borrow_mut().insert(address, object);
            RuntimeValue::Object(address)
        }
        Expr::Assignment { name, value } => {
            let result = eval_value(value, scope);
            scope.variables.insert(name.clone(), result.clone());
            result
        }
        Expr::Unary { prefix, operand } => {
            let value = value_as_int(eval_value(operand, scope));
            match prefix {
                Prefix::Plus => RuntimeValue::Int(value),
                Prefix::Minus => RuntimeValue::Int(-value),
                Prefix::Not => RuntimeValue::Int(i32::from(value == 0)),
            }
        }
        Expr::Binary { operator, left, right } => {
            let left_value = value_as_int(eval_value(left, scope));
            let right_value = value_as_int(eval_value(right, scope));
            RuntimeValue::Int(match operator {
                Operator::Plus => left_value + right_value,
                Operator::Minus => left_value - right_value,
                Operator::Divide => left_value / right_value,
                Operator::Multiply => left_value * right_value,
            })
        }
        Expr::Comparison { operator, left, right } => {
            let left_value = value_as_int(eval_value(left, scope));
            let right_value = value_as_int(eval_value(right, scope));
            RuntimeValue::Int(i32::from(match operator {
                ComparisonOperator::LessThan => left_value < right_value,
                ComparisonOperator::LessThanOrEqual => left_value <= right_value,
                ComparisonOperator::GreaterThan => left_value > right_value,
                ComparisonOperator::GreaterThanOrEqual => left_value >= right_value,
                ComparisonOperator::Equal => left_value == right_value,
                ComparisonOperator::NotEqual => left_value != right_value,
            }))
        }
        Expr::Conditional {
            condition,
            then_branch,
            else_branch,
        } => {
            let branch = if value_as_int(eval_value(condition, scope)) != 0 {
                Some(then_branch)
            } else {
                else_branch.as_ref()
            };
            branch
                .map(|nodes| {
                    nodes
                        .iter()
                        .map(|node| value_as_result(eval_value(node, scope)))
                        .last()
                        .unwrap_or(0)
                })
                .map(RuntimeValue::Int)
                .unwrap_or(RuntimeValue::Int(0))
        }
        Expr::WhileLoop { condition, body } => {
            while value_as_int(eval_value(condition, scope)) != 0 {
                for expression in body {
                    eval_value(expression, scope);
                }
            }
            RuntimeValue::Int(0)
        }
        Expr::DoWhileLoop { body, condition } => {
            loop {
                for expression in body {
                    eval_value(expression, scope);
                }
                if value_as_int(eval_value(condition, scope)) == 0 {
                    break;
                }
            }
            RuntimeValue::Int(0)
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

            let argument_values: Vec<_> = args.iter().map(|arg| eval_value(arg, scope)).collect();
            let mut call_scope = Scope {
                variables: scope.variables.clone(),
                functions: scope.functions.clone(),
                classes: scope.classes.clone(),
                heap: scope.heap.clone(),
            };
            for ((name, _), value) in function_def.params.iter().zip(argument_values) {
                call_scope.variables.insert(name.clone(), value);
            }

            RuntimeValue::Int(eval_function_body(function_def.body, &mut call_scope))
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
