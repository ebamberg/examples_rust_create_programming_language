use super::model::{ComparisonOperator, Expr, Operator, Prefix, Stmt, TypedExpr};

pub fn print_ast(ast: &[Stmt]) {
    println!("AST");
    for (index, stmt) in ast.iter().enumerate() {
        print_statement(stmt, "", index == ast.len() - 1);
    }
}

fn print_statement(stmt: &Stmt, node_prefix: &str, is_last: bool) {
    let branch = if is_last { "\\-- " } else { "|-- " };
    match stmt {
        Stmt::ClassDef { name, fields } => {
            println!("{node_prefix}{branch}ClassDef({name})");
            let child_prefix = format!("{node_prefix}{}", if is_last { "    " } else { "|   " });
            for (index, (field, ty)) in fields.iter().enumerate() {
                let field_branch = if index == fields.len() - 1 { "\\-- " } else { "|-- " };
                println!("{child_prefix}{field_branch}Field({field}: {ty})");
            }
        }
        Stmt::Function {
            name,
            params,
            return_type,
            body,
        } => {
            println!("{node_prefix}{branch}Function({name}, {params:?}) -> {return_type:?}");
            let child_prefix = format!("{node_prefix}{}", if is_last { "    " } else { "|   " });
            for (index, stmt) in body.iter().enumerate() {
                print_statement(stmt, &child_prefix, index == body.len() - 1);
            }
        }
        Stmt::Return(expr) => {
            println!("{node_prefix}{branch}Return");
            let child_prefix = format!("{node_prefix}{}", if is_last { "    " } else { "|   " });
            print_node(expr, &child_prefix, true);
        }
        Stmt::Delete(expr) => {
            println!("{node_prefix}{branch}Delete");
            let child_prefix = format!("{node_prefix}{}", if is_last { "    " } else { "|   " });
            print_node(expr, &child_prefix, true);
        }
        Stmt::Expr(expr) => print_node(expr, node_prefix, is_last),
    }
}

fn print_node(node: &TypedExpr, node_prefix: &str, is_last: bool) {
    let branch = if is_last { "\\-- " } else { "|-- " };
    match &node.expr {
        Expr::Int(value) => println!("{node_prefix}{branch}Int({value})"),
        Expr::Bool(value) => println!("{node_prefix}{branch}Bool({value})"),
        Expr::Variable(name) => println!("{node_prefix}{branch}Variable({name})"),
        Expr::New { class_name } => println!("{node_prefix}{branch}New({class_name})"),
        Expr::Assignment { name, value } => {
            println!("{node_prefix}{branch}Assignment({name})");
            let child_prefix = format!("{node_prefix}{}", if is_last { "    " } else { "|   " });
            print_node(value, &child_prefix, true);
        }
        Expr::Unary { prefix, operand } => {
            println!("{node_prefix}{branch}UnaryExpr({})", prefix_name(prefix));
            let child_prefix = format!("{node_prefix}{}", if is_last { "    " } else { "|   " });
            print_node(operand, &child_prefix, true);
        }
        Expr::Binary {
            operator,
            left,
            right,
        } => {
            println!(
                "{node_prefix}{branch}BinaryExpr({})",
                operator_name(operator)
            );
            let child_prefix = format!("{node_prefix}{}", if is_last { "    " } else { "|   " });
            println!("{child_prefix}|-- Left");
            print_node(left, &format!("{child_prefix}|   "), true);
            println!("{child_prefix}\\-- Right");
            print_node(right, &format!("{child_prefix}    "), true);
        }
        Expr::Call { function, args } => {
            println!("{node_prefix}{branch}Call({function})");
            let child_prefix = format!("{node_prefix}{}", if is_last { "    " } else { "|   " });
            for (index, arg) in args.iter().enumerate() {
                print_node(arg, &child_prefix, index == args.len() - 1);
            }
        }
        Expr::Comparison {
            operator,
            left,
            right,
        } => {
            println!(
                "{node_prefix}{branch}ComparisonExpr({})",
                comparison_operator_name(operator)
            );
            let child_prefix = format!("{node_prefix}{}", if is_last { "    " } else { "|   " });
            print_node(left, &format!("{child_prefix}|   "), false);
            print_node(right, &format!("{child_prefix}    "), true);
        }
        Expr::Conditional {
            condition,
            then_branch,
            else_branch,
        } => {
            println!("{node_prefix}{branch}Conditional");
            let child_prefix = format!("{node_prefix}{}", if is_last { "    " } else { "|   " });
            print_node(condition, &child_prefix, false);
            for (index, expr) in then_branch.iter().enumerate() {
                let has_else = else_branch
                    .as_ref()
                    .is_some_and(|branch| !branch.is_empty());
                print_node(
                    expr,
                    &child_prefix,
                    index == then_branch.len() - 1 && !has_else,
                );
            }
            if let Some(else_branch) = else_branch {
                for (index, expr) in else_branch.iter().enumerate() {
                    print_node(expr, &child_prefix, index == else_branch.len() - 1);
                }
            }
        }
        Expr::WhileLoop { condition, body } => {
            println!("{node_prefix}{branch}WhileLoop");
            let child_prefix = format!("{node_prefix}{}", if is_last { "    " } else { "|   " });
            print_node(condition, &child_prefix, body.is_empty());
            for (index, expr) in body.iter().enumerate() {
                print_node(expr, &child_prefix, index == body.len() - 1);
            }
        }
        Expr::DoWhileLoop { body, condition } => {
            println!("{node_prefix}{branch}DoWhileLoop");
            let child_prefix = format!("{node_prefix}{}", if is_last { "    " } else { "|   " });
            for expr in body {
                print_node(expr, &child_prefix, false);
            }
            print_node(condition, &child_prefix, true);
        }
    }
}

fn operator_name(operator: &Operator) -> &'static str {
    match operator {
        Operator::Plus => "+",
        Operator::Minus => "-",
        Operator::Divide => "/",
        Operator::Multiply => "*",
    }
}

fn comparison_operator_name(operator: &ComparisonOperator) -> &'static str {
    match operator {
        ComparisonOperator::LessThan => "<",
        ComparisonOperator::LessThanOrEqual => "<=",
        ComparisonOperator::GreaterThan => ">",
        ComparisonOperator::GreaterThanOrEqual => ">=",
        ComparisonOperator::Equal => "==",
        ComparisonOperator::NotEqual => "!=",
    }
}

fn prefix_name(prefix: &Prefix) -> &'static str {
    match prefix {
        Prefix::Plus => "+",
        Prefix::Minus => "-",
        Prefix::Not => "!",
    }
}
