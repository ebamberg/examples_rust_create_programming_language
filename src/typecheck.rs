use crate::ast::{ComparisonOperator, Expr, Operator, Prefix, TypedExpr,Type};

use std::{error::Error, fmt};

#[derive(Debug)]
struct TypeCheckError {
    message: String,
}

impl Error for TypeCheckError {}

impl TypeCheckError {
    fn new(t1: Type, t2: Type) -> Self {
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
        _ => Err(TypeCheckError::new(t1, t2)),
    }
}

#[cfg(test)]
mod tests {
    use super::unify;
    use crate::ast::Type;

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
}