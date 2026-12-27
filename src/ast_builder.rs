use crate::ast_model::{ComparisonOperator, Expr, Operator, Prefix, Stmt, Type, TypedExpr};
use crate::parser::Rule;
use pest::{error::Error, iterators::Pair,iterators::Pairs};

pub fn from_parsed_program(pairs: pest::iterators::Pairs<Rule>) -> Result<Vec<Stmt>, Error<Rule>> {
    let mut visitor = AstBuilder;
    let mut statements = Vec::new();

    for pair in pairs {
        match pair.as_rule() {
            Rule::EOI => {}
            _ => statements.push(visitor.visit_statement(pair)?),
        }
    }

    Ok(statements)
}

pub fn from_parsed_pairs(
    pairs: pest::iterators::Pairs<Rule>,
) -> Result<Vec<TypedExpr>, Error<Rule>> {
    let mut visitor = AstBuilder;
    let mut expressions = Vec::new();

    for pair in pairs {
        match pair.as_rule() {
            Rule::Expr | Rule::Assignment | Rule::Conditional => {
                expressions.push(visitor.visit_expression(pair));
            }
            Rule::EOI => {}
            rule => {
                return Err(Error::new_from_span(
                    pest::error::ErrorVariant::CustomError {
                        message: format!("Unexpected rule: {rule:?}"),
                    },
                    pair.as_span(),
                ));
            }
        }
    }

    Ok(expressions)
}

pub fn print_ast(ast: &[Stmt]) {
    println!("AST");
    for (index, stmt) in ast.iter().enumerate() {
        print_statement(stmt, "", index == ast.len() - 1);
    }
}

fn print_statement(stmt: &Stmt, node_prefix: &str, is_last: bool) {
    let branch = if is_last { "\\-- " } else { "|-- " };
    match stmt {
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
        Stmt::Expr(expr) => print_node(expr, node_prefix, is_last),
    }
}

fn print_node(node: &TypedExpr, node_prefix: &str, is_last: bool) {
    let branch = if is_last { "\\-- " } else { "|-- " };
    match &node.expr {
        Expr::Int(value) => println!("{node_prefix}{branch}Int({value})"),
        Expr::Bool(value) => println!("{node_prefix}{branch}Bool({value})"),
        Expr::Variable(name) => println!("{node_prefix}{branch}Variable({name})"),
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
            println!("{node_prefix}{branch}BinaryExpr({})", operator_name(operator));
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
                let has_else = else_branch.as_ref().is_some_and(|branch| !branch.is_empty());
                print_node(expr, &child_prefix, index == then_branch.len() - 1 && !has_else);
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


// Helper functions for visiting the parse tree and constructing the AST.

fn next_as_string(pair: &mut Pairs<'_, Rule>) -> String {
    pair.next().unwrap().as_str().to_owned()
} 

fn next_as_identifier(pair: &mut Pairs<'_, Rule>) -> String {
    pair.next().unwrap().as_str().to_owned()
} 

fn inner_rule(pair: Pair<'_, Rule> ) -> Pairs<'_, Rule> {
    pair.into_inner()
}




// ParseTreeVisitor defines the interface for visiting the parse tree and constructing the AST.

trait ParseTreeVisitor {
    fn visit_statement(&mut self, pair: Pair<Rule>) -> Result<Stmt, Error<Rule>> {
        match pair.as_rule() {
            Rule::Function => Ok(self.visit_function(pair)),
            Rule::Return => Ok(self.visit_return(pair)),
            Rule::Expr => Ok(Stmt::Expr(self.visit_expression(pair))),
            Rule::Assignment | Rule::Conditional => Ok(Stmt::Expr(self.visit_expression(pair))),
            rule => Err(Error::new_from_span(
                pest::error::ErrorVariant::CustomError {
                    message: format!("Unexpected rule: {rule:?}"),
                },
                pair.as_span(),
            )),
        }
    }

    fn visit_expression(&mut self, pair: Pair<Rule>) -> TypedExpr {
        match pair.as_rule() {
            Rule::Expr => self.visit_expression(pair.into_inner().next().unwrap()),
            Rule::Assignment => self.visit_assignment(pair),
            Rule::Comparison => self.visit_comparison(pair),
            Rule::Additive => self.visit_additive(pair),
            Rule::Multiplicative => self.visit_multiplicative(pair),
            Rule::UnaryExpr => self.visit_unary(pair),
            Rule::Conditional => self.visit_conditional(pair),
            Rule::WhileLoop => self.visit_while_loop(pair),
            Rule::DoWhileLoop => self.visit_do_while_loop(pair),
            Rule::Primary => self.visit_primary(pair),
            Rule::Int => self.visit_int(pair),
            Rule::Bool => self.visit_bool(pair),
            unknown => panic!("Unknown expression: {unknown:?}"),
        }
    }

    fn visit_function(&mut self, pair: Pair<Rule>) -> Stmt;
    fn visit_return(&mut self, pair: Pair<Rule>) -> Stmt;
    fn visit_assignment(&mut self, pair: Pair<Rule>) -> TypedExpr;
    fn visit_conditional(&mut self, pair: Pair<Rule>) -> TypedExpr;
    fn visit_while_loop(&mut self, pair: Pair<Rule>) -> TypedExpr;
    fn visit_do_while_loop(&mut self, pair: Pair<Rule>) -> TypedExpr;
    fn visit_comparison(&mut self, pair: Pair<Rule>) -> TypedExpr;
    fn visit_additive(&mut self, pair: Pair<Rule>) -> TypedExpr;
    fn visit_multiplicative(&mut self, pair: Pair<Rule>) -> TypedExpr;
    fn visit_primary(&mut self, pair: Pair<Rule>) -> TypedExpr;
    fn visit_unary(&mut self, pair: Pair<Rule>) -> TypedExpr;
    fn visit_int(&mut self, pair: Pair<Rule>) -> TypedExpr;
    fn visit_bool(&mut self, pair: Pair<Rule>) -> TypedExpr;
}

struct AstBuilder;

impl AstBuilder {
    fn visit_function_block(&mut self, pair: Pair<Rule>) -> Vec<Stmt> {
        inner_rule(pair)
            .map(|pair| {
                self.visit_statement(pair)
                    .expect("function block should contain a statement")
            })
            .collect()
    }

    fn visit_expression_block(&mut self, pair: Pair<Rule>) -> Vec<TypedExpr> {
        inner_rule(pair)
            .map(|pair| self.visit_expression(pair))
            .collect()
    }

    fn visit_type(&self, pair: Pair<Rule>) -> Type {
        match inner_rule(pair).next().map(|child| child.as_rule()) {
            Some(Rule::IntTypeIdent) => Type::Int,
            Some(Rule::BoolTypeIdent) => Type::Bool,
            Some(Rule::VoidTypeIdent) => Type::Void,
            other => panic!("Unknown type in function definition: {other:?}"),
        }
    }

    fn visit_operator(&self, pair: Pair<Rule>) -> Operator {
        match pair.as_str() {
            "+" => Operator::Plus,
            "-" => Operator::Minus,
            "*" => Operator::Multiply,
            "/" => Operator::Divide,
            unknown => panic!("Unknown operator: {unknown}"),
        }
    }

    fn visit_prefix(&self, pair: Pair<Rule>) -> Prefix {
        match pair.as_str() {
            "+" => Prefix::Plus,
            "-" => Prefix::Minus,
            "!" => Prefix::Not,
            unknown => panic!("Unknown prefix: {unknown}"),
        }
    }
}

impl ParseTreeVisitor for AstBuilder {
    fn visit_function(&mut self, pair: Pair<Rule>) -> Stmt {
        let mut inner = inner_rule(pair);
        let name = next_as_identifier(&mut inner);
        let mut params = Vec::new();
        let mut return_type = Type::Void;
        let mut body = None;

        while let Some(child) = inner.next() {
            match child.as_rule() {
                Rule::Identifier => {
                    let type_pair = inner
                        .next()
                        .expect("parameter identifier must be followed by a type");
                    assert_eq!(type_pair.as_rule(), Rule::Type);
                    params.push((child.as_str().to_owned(), self.visit_type(type_pair)));
                }
                Rule::ReturnType => return_type = self.visit_type(child),
                Rule::Block => body = Some(self.visit_function_block(child)),
                rule => panic!("Unexpected child in function definition: {rule:?}"),
            }
        }

        Stmt::Function {
            name,
            params,
            return_type,
            body: body.expect("function definition should contain a block"),
        }
    }

    fn visit_return(&mut self, pair: Pair<Rule>) -> Stmt {
        let mut inner = inner_rule(pair);
        Stmt::Return(self.visit_expression(inner.next().unwrap()))
    }

    fn visit_assignment(&mut self, pair: Pair<Rule>) -> TypedExpr {
        let mut inner = inner_rule(pair);
        let name = next_as_identifier(&mut inner);
        let first_child = inner.next().unwrap();
        let (annotation, initializer) = match first_child.as_rule() {
            Rule::Type => (self.visit_type(first_child), inner.next().unwrap()),
            _ => (Type::Unknown, first_child),
        };

        TypedExpr::new(
            Expr::Assignment {
                name,
                value: Box::new(self.visit_expression(initializer)),
            },
            annotation,
        )
    }

    fn visit_conditional(&mut self, pair: Pair<Rule>) -> TypedExpr {
        let mut inner = inner_rule(pair);
        let condition = self.visit_expression(inner.next().unwrap());
        let then_branch = self.visit_expression_block(inner.next().unwrap());
        let else_branch = inner.next().map(|block| self.visit_expression_block(block));

        TypedExpr::unknown(Expr::Conditional {
            condition: Box::new(condition),
            then_branch,
            else_branch,
        })
    }

    fn visit_while_loop(&mut self, pair: Pair<Rule>) -> TypedExpr {
        let mut inner = inner_rule(pair);
        let condition = self.visit_expression(inner.next().unwrap());
        let body = self.visit_expression_block(inner.next().unwrap());
        TypedExpr::unknown(Expr::WhileLoop {
            condition: Box::new(condition),
            body,
        })
    }

    fn visit_do_while_loop(&mut self, pair: Pair<Rule>) -> TypedExpr {
        let mut inner = inner_rule(pair);
        let body = self.visit_expression_block(inner.next().unwrap());
        let condition = self.visit_expression(inner.next().unwrap());
        TypedExpr::unknown(Expr::DoWhileLoop {
            body,
            condition: Box::new(condition),
        })
    }

    fn visit_comparison(&mut self, pair: Pair<Rule>) -> TypedExpr {
        let mut inner = inner_rule(pair);
        let mut left = self.visit_additive(inner.next().unwrap());

        while let Some(operator_pair) = inner.next() {
            let operator = match operator_pair.as_str() {
                "<" => ComparisonOperator::LessThan,
                "<=" => ComparisonOperator::LessThanOrEqual,
                ">" => ComparisonOperator::GreaterThan,
                ">=" => ComparisonOperator::GreaterThanOrEqual,
                "==" => ComparisonOperator::Equal,
                "!=" => ComparisonOperator::NotEqual,
                unknown => panic!("Unknown comparison operator: {unknown}"),
            };
            let right = self.visit_additive(inner.next().unwrap());
            left = TypedExpr::unknown(Expr::Comparison {
                operator,
                left: Box::new(left),
                right: Box::new(right),
            });
        }

        left
    }

    fn visit_additive(&mut self, pair: Pair<Rule>) -> TypedExpr {
        let mut inner = inner_rule(pair);
        let mut left = self.visit_multiplicative(inner.next().unwrap());

        while let Some(operator_pair) = inner.next() {
            let operator = self.visit_operator(operator_pair);
            let right = self.visit_multiplicative(inner.next().unwrap());
            left = TypedExpr::unknown(Expr::Binary {
                operator,
                left: Box::new(left),
                right: Box::new(right),
            });
        }

        left
    }

    fn visit_multiplicative(&mut self, pair: Pair<Rule>) -> TypedExpr {
        let mut inner = inner_rule(pair);
        let mut left = self.visit_unary(inner.next().unwrap());

        while let Some(operator_pair) = inner.next() {
            let operator = self.visit_operator(operator_pair);
            let right = self.visit_unary(inner.next().unwrap());
            left = TypedExpr::unknown(Expr::Binary {
                operator,
                left: Box::new(left),
                right: Box::new(right),
            });
        }

        left
    }

    fn visit_primary(&mut self, pair: Pair<Rule>) -> TypedExpr {
        match pair.as_rule() {
            Rule::Primary => {
                let first = inner_rule(pair).next().unwrap();
                match first.as_rule() {
                    Rule::Int => self.visit_int(first),
                    Rule::Bool => self.visit_bool(first),
                    Rule::Literal => self.visit_primary(first),
                    Rule::Identifier => {
                        TypedExpr::unknown(Expr::Variable(first.as_str().to_owned()))
                    }
                    Rule::Expr => self.visit_expression(first),
                    unknown => panic!("Unknown primary: {unknown:?}"),
                }
            }
            Rule::Literal => self.visit_expression(pair.into_inner().next().unwrap()),
            Rule::Int => self.visit_int(pair),
            Rule::Bool => self.visit_bool(pair),
            Rule::Expr => self.visit_expression(pair),
            unknown => panic!("Unknown primary: {unknown:?}"),
        }
    }

    fn visit_unary(&mut self, pair: Pair<Rule>) -> TypedExpr {
        let mut inner = inner_rule(pair);
        let first = inner.next().unwrap();
        let (prefix, primary) = if first.as_rule() == Rule::Prefix {
            (Some(self.visit_prefix(first)), inner.next().unwrap())
        } else {
            (None, first)
        };

        let mut expression = self.visit_primary(primary);
        for call_args in inner {
            let args = call_args
                .into_inner()
                .map(|argument| self.visit_expression(argument))
                .collect();
            let function = match expression.expr {
                Expr::Variable(name) => name,
                _ => panic!("Only named functions can be called"),
            };
            expression = TypedExpr::unknown(Expr::Call { function, args });
        }

        match prefix {
            Some(prefix) => TypedExpr::unknown(Expr::Unary {
                prefix,
                operand: Box::new(expression),
            }),
            None => expression,
        }
    }

    fn visit_int(&mut self, pair: Pair<Rule>) -> TypedExpr {
        TypedExpr::new(Expr::Int(pair.as_str().parse().unwrap()), Type::Int)
    }

    fn visit_bool(&mut self, pair: Pair<Rule>) -> TypedExpr {
        TypedExpr::new(Expr::Bool(pair.as_str() == "true"), Type::Bool)
    }
}
