use crate::parser::Rule;
use pest::error::Error;


#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Type {        
    Int,
    Bool,
    Void,
    Function { param_types: Vec<Type>, return_type: Box<Type> },
    Unknown,
}

#[derive(Debug)]
pub enum Operator {
    Plus,
    Minus,
    Multiply,
    Divide,
}

#[derive(Debug)]
pub enum Prefix {
    Plus,
    Minus,
    Not,
}

#[derive(Debug)]
pub enum ComparisonOperator {
    LessThan,
    LessThanOrEqual,
    GreaterThan,
    GreaterThanOrEqual,
    Equal,
    NotEqual,
}

#[derive(Debug)]
pub struct TypedExpr {
    pub expr: Expr,
    pub ty: Type,
}


impl TypedExpr {
    pub fn new(expr: Expr, ty: Type) -> Self {
        TypedExpr { expr, ty }
    }

    pub fn unknown(expr: Expr) -> Self {
        TypedExpr {
            expr,
            ty: Type::Unknown,
        }
    }
}

#[derive(Debug)]
pub enum Stmt {
    Function {
        name: String,
        params: Vec<(String, Type)>,
        return_type: Type,
        body: Vec<Stmt>,
    },
    Return(TypedExpr),
    Expr(TypedExpr),
}


#[derive(Debug)]
pub enum Expr {
    Int(i32),
    Bool(bool),
    Variable(String),
    Assignment {
        name: String,
        value: Box<TypedExpr>,
    },
    Unary {
        prefix: Prefix,
        operand: Box<TypedExpr>,
    },
    Call {
        function: String,
        args: Vec<TypedExpr>,
    },
    Binary {
        operator: Operator,
        left: Box<TypedExpr>,
        right: Box<TypedExpr>,
    },
    Comparison {
        operator: ComparisonOperator,
        left: Box<TypedExpr>,
        right: Box<TypedExpr>,
    },
    Conditional {
        condition: Box<TypedExpr>,
        then_branch: Vec<TypedExpr>,
        else_branch: Option<Vec<TypedExpr>>,
    },
    WhileLoop {
        condition: Box<TypedExpr>,
        body: Vec<TypedExpr>,
    },
    DoWhileLoop {
        body: Vec<TypedExpr>,
        condition: Box<TypedExpr>,
    },
}

pub fn from_parsed_program(pairs: pest::iterators::Pairs<Rule>) -> Result<Vec<Stmt>, Error<Rule>> {
    let mut statements = Vec::new();

    for pair in pairs {
        match pair.as_rule() {
            Rule::Function => statements.push(function_to_ast(pair)),
            Rule::Return => statements.push(return_to_ast(pair)),
            Rule::Expr => statements.push(Stmt::Expr(expr_to_ast(pair))),
            Rule::Assignment => statements.push(Stmt::Expr(assignment_to_ast(pair))),
            Rule::Conditional => statements.push(Stmt::Expr(conditional_to_ast(pair))),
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

    Ok(statements)
}

pub fn from_parsed_pairs(pairs: pest::iterators::Pairs<Rule>) -> Result<Vec<TypedExpr>, Error<Rule>> {
    let mut ast: Vec<TypedExpr> = Vec::new();

    for pair in pairs {
        match pair.as_rule() {
            Rule::Expr => ast.push(expr_to_ast(pair)),
            Rule::Assignment => ast.push(assignment_to_ast(pair)),
            Rule::Conditional => ast.push(conditional_to_ast(pair)),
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

    Ok(ast)
}

fn type_from_pair(pair: pest::iterators::Pair<Rule>) -> Type {
    // A `Type` parse node contains exactly one of these concrete type nodes.
    let mut inner = pair.into_inner();
    match inner.next().map(|child| child.as_rule()) {
        Some(Rule::IntTypeIdent) => Type::Int,
        Some(Rule::BoolTypeIdent) => Type::Bool,
        Some(Rule::VoidTypeIdent) => Type::Void,
        other => panic!("Unknown type in function definition: {other:?}"),
    }
}

fn function_to_ast(pair: pest::iterators::Pair<Rule>) -> Stmt {
    let mut inner = pair.into_inner();
    let name = inner.next().unwrap().as_str().to_owned();

    // Parameters are stored directly as `(name, type)` tuples.
    let mut params = Vec::new();
    let mut return_type = Type::Void;
    let mut body = None;

    while let Some(child) = inner.next() {
        match child.as_rule() {
            Rule::Identifier => {
                // A parameter is encoded by the grammar as Identifier ~ ":" ~ Type.
                // Pest's silent TypedParam and colon are not emitted, so the next
                // child is the parameter's Type node.
                let type_pair = inner
                    .next()
                    .expect("parameter identifier must be followed by a type");

                assert_eq!(type_pair.as_rule(), Rule::Type);

                params.push((
                    child.as_str().to_owned(),
                    type_from_pair(type_pair),
                ));
            }
            Rule::ReturnType => {
                // If it was not consumed as a parameter type, this is the
                // function's return type.
                return_type = type_from_pair(child);
            }
            Rule::Block => body = Some(block_to_stmts(child)),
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

fn return_to_ast(pair: pest::iterators::Pair<Rule>) -> Stmt {
    let value = expr_to_ast(pair.into_inner().next().unwrap());
    Stmt::Return(value)
}

fn block_to_stmts(pair: pest::iterators::Pair<Rule>) -> Vec<Stmt> {
    pair.into_inner()
        .map(|pair| match pair.as_rule() {
            Rule::Function => function_to_ast(pair),
            Rule::Return => return_to_ast(pair),
            Rule::Expr => Stmt::Expr(expr_to_ast(pair)),
            Rule::Assignment => Stmt::Expr(assignment_to_ast(pair)),
            Rule::Conditional => Stmt::Expr(conditional_to_ast(pair)),
            rule => panic!("Unexpected statement in block: {rule:?}"),
        })
        .collect()
}

fn assignment_to_ast(pair: pest::iterators::Pair<Rule>) -> TypedExpr {
    let mut inner = pair.into_inner();
    let name = inner.next().unwrap().as_str().to_owned();
    let first_child = inner.next().unwrap();
    let (annotation, initializer) = match first_child.as_rule() {
        Rule::Type => (type_from_pair(first_child), inner.next().unwrap()),
        _ => (Type::Unknown, first_child),
    };
    // Keep an explicit annotation on the expression so type checking can validate it.
    let value = expr_to_ast(initializer);
    TypedExpr::new(
        Expr::Assignment {
            name,
            value: Box::new(value),
        },
        annotation,
    )
}

fn expr_to_ast(pair: pest::iterators::Pair<Rule>) -> TypedExpr {
    match pair.as_rule() {
        Rule::Expr => expr_to_ast(pair.into_inner().next().unwrap()),
        Rule::Comparison => comparison_to_ast(pair),
        Rule::Additive => additive_to_ast(pair),
        Rule::Multiplicative => multiplicative_to_ast(pair),
        Rule::UnaryExpr => unary_expr_to_ast(pair),
        Rule::Conditional => conditional_to_ast(pair),
        Rule::WhileLoop => while_loop_to_ast(pair),
        Rule::DoWhileLoop => do_while_loop_to_ast(pair),
        Rule::Primary => primary_to_ast(pair),
        Rule::Int => int_to_ast(pair),
        Rule::Bool => bool_to_ast(pair),
        unknown => panic!("Unknown expression: {:?}", unknown),
    }
}

fn comparison_to_ast(pair: pest::iterators::Pair<Rule>) -> TypedExpr {
    let mut inner = pair.into_inner();
    let mut left = additive_to_ast(inner.next().unwrap());

    while let Some(operator_pair) = inner.next() {
        let operator = comparison_operator_to_ast(operator_pair);
        let right = additive_to_ast(inner.next().unwrap());
        left = TypedExpr::unknown(Expr::Comparison {
            operator,
            left: Box::new(left),
            right: Box::new(right),
        });
    }

    left
}

fn comparison_operator_to_ast(pair: pest::iterators::Pair<Rule>) -> ComparisonOperator {
    match pair.as_str() {
        "<" => ComparisonOperator::LessThan,
        "<=" => ComparisonOperator::LessThanOrEqual,
        ">" => ComparisonOperator::GreaterThan,
        ">=" => ComparisonOperator::GreaterThanOrEqual,
        "==" => ComparisonOperator::Equal,
        "!=" => ComparisonOperator::NotEqual,
        unknown => panic!("Unknown comparison operator: {unknown}"),
    }
}

fn conditional_to_ast(pair: pest::iterators::Pair<Rule>) -> TypedExpr {
    let mut inner = pair.into_inner();
    let condition = expr_to_ast(inner.next().unwrap());
    let then_branch = block_to_ast(inner.next().unwrap());
    let else_branch = inner.next().map(block_to_ast);

    TypedExpr::unknown(Expr::Conditional {
        condition: Box::new(condition),
        then_branch,
        else_branch,
    })
}

fn while_loop_to_ast(pair: pest::iterators::Pair<Rule>) -> TypedExpr {
    let mut inner = pair.into_inner();
    let condition = expr_to_ast(inner.next().unwrap());
    let body = block_to_ast(inner.next().unwrap());
    TypedExpr::unknown(Expr::WhileLoop {
        condition: Box::new(condition),
        body,
    })
}

fn do_while_loop_to_ast(pair: pest::iterators::Pair<Rule>) -> TypedExpr {
    let mut inner = pair.into_inner();
    let body = block_to_ast(inner.next().unwrap());
    let condition = expr_to_ast(inner.next().unwrap());
    TypedExpr::unknown(Expr::DoWhileLoop {
        body,
        condition: Box::new(condition),
    })
}

fn block_to_ast(pair: pest::iterators::Pair<Rule>) -> Vec<TypedExpr> {
    pair.into_inner()
        .map(|pair| match pair.as_rule() {
            Rule::Expr => expr_to_ast(pair),
            Rule::Assignment => assignment_to_ast(pair),
            Rule::Conditional => conditional_to_ast(pair),
            Rule::WhileLoop => while_loop_to_ast(pair),
            Rule::DoWhileLoop => do_while_loop_to_ast(pair),
            rule => panic!("Unexpected statement in block: {rule:?}"),
        })
        .collect()
}

fn additive_to_ast(pair: pest::iterators::Pair<Rule>) -> TypedExpr {
    let mut inner = pair.into_inner();
    let mut left = multiplicative_to_ast(inner.next().unwrap());

    while let Some(operator_pair) = inner.next() {
        let operator = operator_to_ast(operator_pair);
        let right = multiplicative_to_ast(inner.next().unwrap());
        left = TypedExpr::unknown(Expr::Binary {
            operator,
            left: Box::new(left),
            right: Box::new(right),
        });
    }

    left
}

fn multiplicative_to_ast(pair: pest::iterators::Pair<Rule>) -> TypedExpr {
    let mut inner = pair.into_inner();
    let mut left = unary_expr_to_ast(inner.next().unwrap());

    while let Some(operator_pair) = inner.next() {
        let operator = operator_to_ast(operator_pair);
        let right = unary_expr_to_ast(inner.next().unwrap());
        left = TypedExpr::unknown(Expr::Binary {
            operator,
            left: Box::new(left),
            right: Box::new(right),
        });
    }

    left
}

fn primary_to_ast(pair: pest::iterators::Pair<Rule>) -> TypedExpr {
    match pair.as_rule() {
        Rule::Primary => {
            let first = pair.into_inner().next().unwrap();
            match first.as_rule() {
                Rule::Int => int_to_ast(first),
                Rule::Bool => bool_to_ast(first),
                Rule::Literal => primary_to_ast(first),
                Rule::Identifier => TypedExpr::unknown(Expr::Variable(first.as_str().to_owned())),
                Rule::Expr => expr_to_ast(first),
                unknown => panic!("Unknown primary: {:?}", unknown),
            }
        }
        Rule::Literal => {
            let literal = pair.into_inner().next().unwrap();
            match literal.as_rule() {
                Rule::Int => int_to_ast(literal),
                Rule::Bool => bool_to_ast(literal),
                unknown => panic!("Unknown literal: {:?}", unknown),
            }
        }
        Rule::Int => int_to_ast(pair),
        Rule::Bool => bool_to_ast(pair),
        Rule::Expr => expr_to_ast(pair),
        unknown => panic!("Unknown primary: {:?}", unknown),
    }
}

fn unary_expr_to_ast(pair: pest::iterators::Pair<Rule>) -> TypedExpr {
    let mut inner = pair.into_inner();
    let first = inner.next().unwrap();

    let (prefix, primary) = if first.as_rule() == Rule::Prefix {
        (Some(prefix_to_ast(first)), inner.next().unwrap())
    } else {
        (None, first)
    };

    let mut expression = primary_to_ast(primary);
    for call_args in inner {
        let args = call_args.into_inner().map(expr_to_ast).collect();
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


fn operator_to_ast(pair: pest::iterators::Pair<Rule>) -> Operator {
    match pair.as_str() {
        "+" => Operator::Plus,
        "-" => Operator::Minus,
        "*" => Operator::Multiply,
        "/" => Operator::Divide,
        unknown => panic!("Unknown operator: {unknown}"),
    }
}

fn prefix_to_ast(pair: pest::iterators::Pair<Rule>) -> Prefix {
    match pair.as_str() {
        "+" => Prefix::Plus,
        "-" => Prefix::Minus,
        "!" => Prefix::Not,
        unknown => panic!("Unknown prefix: {unknown}"),
    }
}

fn int_to_ast(pair: pest::iterators::Pair<Rule>) -> TypedExpr {
    let int: i32 = pair.as_str().parse().unwrap();
    TypedExpr::new(Expr::Int(int), Type::Int)
}

fn bool_to_ast(pair: pest::iterators::Pair<Rule>) -> TypedExpr {
    TypedExpr::new(Expr::Bool(pair.as_str() == "true"), Type::Bool)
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
        Stmt::Function { name, params, return_type, body } => {
            println!("{node_prefix}{branch}Function({name}, {params:?}) -> {return_type:?}");
            let child_prefix = format!("{node_prefix}{}   ", if is_last { "    " } else { "|" });
            for (index, stmt) in body.iter().enumerate() {
                print_statement(stmt, &child_prefix, index == body.len() - 1);
            }
        }
        Stmt::Return(expr) => {
            println!("{node_prefix}{branch}Return");
            let child_prefix = format!("{node_prefix}{}   ", if is_last { "    " } else { "|" });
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
            let child_prefix = format!("{node_prefix}{}   ", if is_last { "    " } else { "|" });
            print_node(value, &child_prefix, true);
        }
        Expr::Unary { prefix, operand } => {
            println!("{node_prefix}{branch}UnaryExpr({})", prefix_name(prefix));
            let child_prefix = format!("{node_prefix}{}   ", if is_last { "    " } else { "|" });
            print_node(operand, &child_prefix, true);
        }
        Expr::Binary {
            operator,
            left,
            right,
        } => {
            println!("{node_prefix}{branch}BinaryExpr({})", operator_name(operator));
            let child_prefix = format!("{node_prefix}{}   ", if is_last { "    " } else { "|" });
            println!("{child_prefix}|-- Left");
            let left_prefix = format!("{child_prefix}|   ");
            print_node(left, &left_prefix, true);
            println!("{child_prefix}\\-- Right");
            let right_prefix = format!("{child_prefix}    ");
            print_node(right, &right_prefix, true);
        }
        Expr::Call { function, args } => {
            println!("{node_prefix}{branch}Call({function})");
            let child_prefix = format!("{node_prefix}{}   ", if is_last { "    " } else { "|" });
            for (index, arg) in args.iter().enumerate() {
                let is_last_arg = index == args.len() - 1;
                print_node(arg, &child_prefix, is_last_arg);
            }
        }
        Expr::Comparison {
            operator,
            left,
            right,
        } => {
            println!("{node_prefix}{branch}ComparisonExpr({})", comparison_operator_name(operator));
            let child_prefix = format!("{node_prefix}{}   ", if is_last { "    " } else { "|" });
            print_node(left, &format!("{child_prefix}|   "), true);
            print_node(right, &format!("{child_prefix}    "), true);
        }
        Expr::Conditional {
            condition,
            then_branch,
            else_branch,
        } => {
            println!("{node_prefix}{branch}Conditional");
            let child_prefix = format!("{node_prefix}{}   ", if is_last { "    " } else { "|" });
            print_node(condition, &child_prefix, true);
            for node in then_branch {
                print_node(node, &child_prefix, true);
            }
            if let Some(nodes) = else_branch {
                for node in nodes {
                    print_node(node, &child_prefix, true);
                }
            }
        }
        Expr::WhileLoop { condition, body } => {
            println!("{node_prefix}{branch}WhileLoop");
            let child_prefix = format!("{node_prefix}{}   ", if is_last { "    " } else { "|" });
            print_node(condition, &child_prefix, false);
            for (index, node) in body.iter().enumerate() {
                print_node(node, &child_prefix, index == body.len() - 1);
            }
        }
        Expr::DoWhileLoop { body, condition } => {
            println!("{node_prefix}{branch}DoWhileLoop");
            let child_prefix = format!("{node_prefix}{}   ", if is_last { "    " } else { "|" });
            for (index, node) in body.iter().enumerate() {
                print_node(node, &child_prefix, index == body.len());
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

