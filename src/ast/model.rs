
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Type {        
    Int,
    Bool,
    Void,
    Class(String),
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
    ClassDef {
        name: String,
        fields: Vec<(String, String)>,
    },
    Function {
        name: String,
        params: Vec<(String, Type)>,
        return_type: Type,
        body: Vec<Stmt>,
    },
    Delete(TypedExpr),
    Return(TypedExpr),
    Expr(TypedExpr),
}


#[derive(Debug)]
pub enum Expr {
    Int(i32),
    Bool(bool),
    Variable(String),
    New {
        class_name: String,
    },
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

