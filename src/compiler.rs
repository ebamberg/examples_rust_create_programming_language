use crate::ast::model::{ComparisonOperator, Expr, Operator, Prefix, Stmt, TypedExpr};

use inkwell::builder::Builder;
use inkwell::context::Context;
use inkwell::execution_engine::JitFunction;
use inkwell::module::Module;
use inkwell::types::IntType;
use inkwell::AddressSpace;
use inkwell::values::PointerValue;
use inkwell::values::{BasicMetadataValueEnum, FunctionValue, IntValue};
use inkwell::IntPredicate;
use std::collections::HashMap;

const ENTRYPOINT_FN_PREFIX: &str = "jit_";

#[derive(Clone)]
struct CompiledFunction<'ctx> {
    value: FunctionValue<'ctx>,
    captures: Vec<String>,
}

pub fn new_compiler_context() -> Context {
    println!("Creating new compiler context...");
    Context::create()
}

pub fn compile<'ctx>(context: &'ctx Context, program: Vec<Stmt>) -> Module<'ctx> {
    let module = context.create_module("main_module");
    for stmt in &program {
        if let Stmt::ClassDef { name, fields } = stmt {
            let struct_type = context.opaque_struct_type(name);
            let field_types = vec![context.i64_type().into(); fields.len().max(1)];
            struct_type.set_body(&field_types, false);
        }
    }
    let functions = compile_function_group(
        context,
        &module,
        &program,
        &[],
        &[],
        &HashMap::new(),
    );
    let executable_statements: Vec<_> = program
        .iter()
        .filter_map(|stmt| match stmt {
            Stmt::Expr(_) | Stmt::Delete(_) => Some(stmt),
            Stmt::ClassDef { .. } | Stmt::Function { .. } | Stmt::Return(_) => None,
        })
        .collect();
    compile_expression_entries(context, &module, &executable_statements, &functions);
    module
}

fn compile_expression_entries<'ctx>(
    context: &'ctx Context,
    module: &Module<'ctx>,
    statements: &[&Stmt],
    functions: &HashMap<String, CompiledFunction<'ctx>>,
) {
    let builder = context.create_builder();
    let i32_type = context.i64_type();
    let mut variables = HashMap::new();

    let fn_entrypoint_interface = i32_type.fn_type(&[], false);
    for (index, stmt) in statements.iter().enumerate() {
        let function_name = format!("{ENTRYPOINT_FN_PREFIX}{index}");
        let fn_entrypoint = module.add_function(&function_name, fn_entrypoint_interface, None);
        let entry_basic_block = context.append_basic_block(fn_entrypoint, "entry");
        builder.position_at_end(entry_basic_block);

        let result = match stmt {
            Stmt::Expr(expression) => {
                compile_expression(&builder, i32_type, expression, module, &mut variables, functions)
            }
            Stmt::Delete(operand) => {
                compile_delete(&builder, i32_type, operand, module, &mut variables, functions);
                i32_type.const_zero()
            }
            _ => unreachable!(),
        };
        builder.build_return(Some(&result)).unwrap();
    }
}

fn compile_function_group<'ctx>(
    context: &'ctx Context,
    module: &Module<'ctx>,
    declarations: &[Stmt],
    available_variables: &[String],
    scope_path: &[String],
    inherited_functions: &HashMap<String, CompiledFunction<'ctx>>,
) -> HashMap<String, CompiledFunction<'ctx>> {
    let i32_type = context.i64_type();
    // Keep enclosing functions visible, then let declarations in this group shadow them.
    let mut functions = inherited_functions.clone();
    let mut current_functions = Vec::new();

    // Register every function before compiling bodies so forward and recursive calls resolve.
    for stmt in declarations {
        let Stmt::Function {
            name, params, body, ..
        } = stmt
        else {
            continue;
        };
        // Captures are hidden leading parameters; explicit parameters take precedence by name.
        let captures: Vec<_> = available_variables
            .iter()
            .filter(|capture| !params.iter().any(|(param, _)| param == *capture))
            .cloned()
            .collect();
        let parameter_types = vec![i32_type.into(); captures.len() + params.len()];
        let function_type = i32_type.fn_type(&parameter_types, false);
        // Use the lexical path for a unique backend symbol while calls use the source name.
        let mut function_path = scope_path.to_vec();
        function_path.push(name.clone());
        let function_name = mangle_function_name(&function_path);
        let function = module.add_function(&function_name, function_type, None);
        let compiled = CompiledFunction {
            value: function,
            captures,
        };
        // Source-level calls resolve by name to the compiled LLVM function and capture list.
        functions.insert(name.clone(), compiled.clone());
        current_functions.push((
            params.as_slice(),
            body.as_slice(),
            function_path,
            compiled.clone(),
        ));
    }

    // Compile bodies only after this scope's complete function map has been built.
    for (params, body, function_path, compiled) in current_functions {
        let mut local_names = compiled.captures.clone();
        local_names.extend(params.iter().map(|(name, _)| name.clone()));
        local_names.extend(assigned_names(body));
        deduplicate_names(&mut local_names);

        // Recursively compile nested declarations with this function's locals and scope path.
        let nested_functions = compile_function_group(
            context,
            module,
            body,
            &local_names,
            &function_path,
            &functions,
        );
        compile_function_body(
            context,
            module,
            compiled,
            params,
            body,
            &local_names,
            &nested_functions,
        );
    }

    functions
}

fn mangle_function_name(scope_path: &[String]) -> String {
    scope_path.join(".")
}

fn assigned_names(statements: &[Stmt]) -> Vec<String> {
    let mut names = Vec::new();
    for stmt in statements {
        match stmt {
            Stmt::Expr(expression) | Stmt::Return(expression) | Stmt::Delete(expression) => {
                collect_assigned_names(expression, &mut names);
            }
            Stmt::ClassDef { .. } | Stmt::Function { .. } => {}
        }
    }
    names
}

fn collect_assigned_names(expression: &TypedExpr, names: &mut Vec<String>) {
    match &expression.expr {
        Expr::Assignment { name, value } => {
            names.push(name.clone());
            collect_assigned_names(value, names);
        }
        Expr::Unary { operand, .. } => collect_assigned_names(operand, names),
        Expr::Call { args, .. } => {
            for arg in args {
                collect_assigned_names(arg, names);
            }
        }
        Expr::Binary { left, right, .. } | Expr::Comparison { left, right, .. } => {
            collect_assigned_names(left, names);
            collect_assigned_names(right, names);
        }
        Expr::Conditional {
            condition,
            then_branch,
            else_branch,
        } => {
            collect_assigned_names(condition, names);
            for expression in then_branch {
                collect_assigned_names(expression, names);
            }
            if let Some(else_branch) = else_branch {
                for expression in else_branch {
                    collect_assigned_names(expression, names);
                }
            }
        }
        Expr::WhileLoop { condition, body } | Expr::DoWhileLoop { condition, body } => {
            collect_assigned_names(condition, names);
            for expression in body {
                collect_assigned_names(expression, names);
            }
        }
        Expr::Int(_) | Expr::Bool(_) | Expr::Variable(_) | Expr::New { .. } => {}
    }
}

fn deduplicate_names(names: &mut Vec<String>) {
    let mut unique = Vec::new();
    for name in names.drain(..) {
        if !unique.contains(&name) {
            unique.push(name);
        }
    }
    *names = unique;
}
fn compile_function_body<'ctx>(
    context: &'ctx Context,
    module: &Module<'ctx>,
    compiled: CompiledFunction<'ctx>,
    params: &[(String, crate::ast::model::Type)],
    body: &[Stmt],
    variable_names: &[String],
    functions: &HashMap<String, CompiledFunction<'ctx>>,
) {
    let builder = context.create_builder();
    let i32_type = context.i64_type();
    let entry = context.append_basic_block(compiled.value, "entry");
    builder.position_at_end(entry);

    let mut variables = HashMap::new();
    for name in variable_names {
        let pointer = builder.build_alloca(i32_type, name).unwrap();
        variables.insert(name.clone(), pointer);
    }

    for (index, name) in compiled.captures.iter().enumerate() {
        let argument = compiled
            .value
            .get_nth_param(index as u32)
            .unwrap()
            .into_int_value();
        builder.build_store(variables[name], argument).unwrap();
    }
    for (index, (name, _)) in params.iter().enumerate() {
        let argument_index = compiled.captures.len() + index;
        let argument = compiled
            .value
            .get_nth_param(argument_index as u32)
            .unwrap()
            .into_int_value();
        builder.build_store(variables[name], argument).unwrap();
    }

    let mut result = i32_type.const_zero();
    let mut returned = false;
    for stmt in body {
        match stmt {
            Stmt::Expr(expression) => {
                result = compile_expression(
                    &builder,
                    i32_type,
                    expression,
                    module,
                    &mut variables,
                    functions,
                );
            }
            Stmt::Return(expression) => {
                result = compile_expression(
                    &builder,
                    i32_type,
                    expression,
                    module,
                    &mut variables,
                    functions,
                );
                builder.build_return(Some(&result)).unwrap();
                returned = true;
                break;
            }
            Stmt::Delete(operand) => {
                compile_delete(&builder, i32_type, operand, module, &mut variables, functions);
            }
            Stmt::ClassDef { .. } | Stmt::Function { .. } => {}
        }
    }
    if !returned {
        builder.build_return(Some(&result)).unwrap();
    }
}

pub fn print_intermediate_code(module: &Module<'_>) {
    println!(
        "Generated LLVM IR: {}",
        module.print_to_string().to_string()
    );
}

pub fn execute_jit(module: inkwell::module::Module) -> Vec<i32> {
    println!("Executing JIT...");

    let mut expression_count = 0;
    while module
        .get_function(&format!("{ENTRYPOINT_FN_PREFIX}{expression_count}"))
        .is_some()
    {
        expression_count += 1;
    }

    let execution_engine = module
        .create_jit_execution_engine(inkwell::OptimizationLevel::None)
        .unwrap();

    let mut results = Vec::with_capacity(expression_count);
    for index in 0..expression_count {
        let function_name = format!("{ENTRYPOINT_FN_PREFIX}{index}");
        unsafe {
            type EntryFn = unsafe extern "C" fn() -> i64;
            let jit_entrypoint: JitFunction<EntryFn> =
                execution_engine.get_function(&function_name).unwrap();
            let result = jit_entrypoint.call() as i32;
            println!("Result of expression {}: {}", index + 1, result);
            results.push(result);
        }
    }

    results
}

fn compile_expression<'ctx>(
    builder: &Builder<'ctx>,
    i32_type: IntType<'ctx>,
    node: &TypedExpr,
    module: &Module<'ctx>,
    variables: &mut HashMap<String, PointerValue<'ctx>>,
    functions: &HashMap<String, CompiledFunction<'ctx>>,
) -> IntValue<'ctx> {
    match &node.expr {
        Expr::Int(value) => i32_type.const_int(*value as u64, true),
        Expr::Bool(value) => i32_type.const_int(u64::from(*value), false),
        Expr::New { class_name } => {
            let context = module.get_context();
            let struct_type = context
                .get_struct_type(class_name)
                .unwrap_or_else(|| panic!("Undefined class in compiler: {class_name}"));
            let object = builder.build_malloc(struct_type, "new_object").unwrap();
            for index in 0..struct_type.count_fields() {
                let field = builder
                    .build_struct_gep(struct_type, object, index, "initialize_field")
                    .unwrap();
                builder.build_store(field, i32_type.const_zero()).unwrap();
            }
            builder.build_ptr_to_int(object, i32_type, "object_address").unwrap()
        }
        Expr::Variable(name) => {
            let pointer = variable_pointer(module, i32_type, variables, name);
            builder
                .build_load(i32_type, pointer, "load_variable")
                .unwrap()
                .into_int_value()
        }
        Expr::Assignment { name, value } => {
            let result = compile_expression(builder, i32_type, value, module, variables, functions);
            let pointer = variable_pointer(module, i32_type, variables, name);
            builder.build_store(pointer, result).unwrap();
            result
        }
        Expr::Unary { prefix, operand } => {
            let value =
                compile_expression(builder, i32_type, operand, module, variables, functions);
            match prefix {
                Prefix::Plus => value,
                Prefix::Minus => value.const_neg(),
                Prefix::Not => {
                    let is_false = builder
                        .build_int_compare(
                            IntPredicate::EQ,
                            value,
                            i32_type.const_zero(),
                            "logical_not",
                        )
                        .unwrap();
                    builder
                        .build_int_z_extend(is_false, i32_type, "logical_not_result")
                        .unwrap()
                }
            }
        }
        Expr::Binary {
            operator,
            left,
            right,
        } => {
            let left_value =
                compile_expression(builder, i32_type, left, module, variables, functions);
            let right_value =
                compile_expression(builder, i32_type, right, module, variables, functions);
            match operator {
                Operator::Plus => builder
                    .build_int_add(left_value, right_value, "add_result")
                    .unwrap(),
                Operator::Minus => builder
                    .build_int_sub(left_value, right_value, "sub_result")
                    .unwrap(),
                Operator::Multiply => builder
                    .build_int_mul(left_value, right_value, "mul_result")
                    .unwrap(),
                Operator::Divide => builder
                    .build_int_signed_div(left_value, right_value, "div_result")
                    .unwrap(),
            }
        }
        Expr::Comparison {
            operator,
            left,
            right,
        } => {
            let left_value =
                compile_expression(builder, i32_type, left, module, variables, functions);
            let right_value =
                compile_expression(builder, i32_type, right, module, variables, functions);
            let predicate = match operator {
                ComparisonOperator::LessThan => IntPredicate::SLT,
                ComparisonOperator::LessThanOrEqual => IntPredicate::SLE,
                ComparisonOperator::GreaterThan => IntPredicate::SGT,
                ComparisonOperator::GreaterThanOrEqual => IntPredicate::SGE,
                ComparisonOperator::Equal => IntPredicate::EQ,
                ComparisonOperator::NotEqual => IntPredicate::NE,
            };
            let comparison = builder
                .build_int_compare(predicate, left_value, right_value, "comparison")
                .unwrap();
            builder
                .build_int_z_extend(comparison, i32_type, "comparison_result")
                .unwrap()
        }
        Expr::Call { function, args } => {
            let compiled = functions
                .get(function)
                .unwrap_or_else(|| panic!("Undefined function in compiler: {function}"));
            let mut argument_values = Vec::<BasicMetadataValueEnum<'ctx>>::new();
            for capture in &compiled.captures {
                let pointer = variable_pointer(module, i32_type, variables, capture);
                let value = builder
                    .build_load(i32_type, pointer, "load_capture")
                    .unwrap()
                    .into_int_value();
                argument_values.push(value.into());
            }
            for arg in args {
                let value =
                    compile_expression(builder, i32_type, arg, module, variables, functions);
                argument_values.push(value.into());
            }
            builder
                .build_call(compiled.value, &argument_values, "function_call")
                .unwrap()
                .try_as_basic_value()
                .unwrap_basic()
                .into_int_value()
        }
        Expr::Conditional {
            condition,
            then_branch,
            else_branch,
        } => {
            let condition_value =
                compile_expression(builder, i32_type, condition, module, variables, functions);
            let condition = builder
                .build_int_compare(
                    IntPredicate::NE,
                    condition_value,
                    i32_type.const_zero(),
                    "if_condition",
                )
                .unwrap();
            let function = builder.get_insert_block().unwrap().get_parent().unwrap();
            let then_block = module.get_context().append_basic_block(function, "if_then");
            let else_block = module.get_context().append_basic_block(function, "if_else");
            let merge_block = module
                .get_context()
                .append_basic_block(function, "if_merge");
            builder
                .build_conditional_branch(condition, then_block, else_block)
                .unwrap();

            builder.position_at_end(then_block);
            let then_value =
                compile_expression_block(builder, i32_type, then_branch, module, variables, functions);
            let then_exit = builder.get_insert_block().unwrap();
            builder.build_unconditional_branch(merge_block).unwrap();

            builder.position_at_end(else_block);
            let else_value = else_branch
                .as_ref()
                .map(|nodes| compile_expression_block(builder, i32_type, nodes, module, variables, functions))
                .unwrap_or_else(|| i32_type.const_zero());
            let else_exit = builder.get_insert_block().unwrap();
            builder.build_unconditional_branch(merge_block).unwrap();

            builder.position_at_end(merge_block);
            let result = builder.build_phi(i32_type, "if_result").unwrap();
            result.add_incoming(&[(&then_value, then_exit), (&else_value, else_exit)]);
            result.as_basic_value().into_int_value()
        }
        Expr::WhileLoop { condition, body } => {
            let function = builder.get_insert_block().unwrap().get_parent().unwrap();
            let condition_block = module
                .get_context()
                .append_basic_block(function, "while_condition");
            let body_block = module.get_context().append_basic_block(function, "while_body");
            let exit_block = module.get_context().append_basic_block(function, "while_exit");
            builder.build_unconditional_branch(condition_block).unwrap();

            builder.position_at_end(condition_block);
            let condition_value =
                compile_expression(builder, i32_type, condition, module, variables, functions);
            let condition_value = builder
                .build_int_compare(
                    IntPredicate::NE,
                    condition_value,
                    i32_type.const_zero(),
                    "while_test",
                )
                .unwrap();
            builder
                .build_conditional_branch(condition_value, body_block, exit_block)
                .unwrap();

            builder.position_at_end(body_block);
            compile_expression_block(builder, i32_type, body, module, variables, functions);
            builder.build_unconditional_branch(condition_block).unwrap();
            builder.position_at_end(exit_block);
            i32_type.const_zero()
        }
        Expr::DoWhileLoop { body, condition } => {
            let function = builder.get_insert_block().unwrap().get_parent().unwrap();
            let body_block = module.get_context().append_basic_block(function, "do_while_body");
            let condition_block = module
                .get_context()
                .append_basic_block(function, "do_while_condition");
            let exit_block = module
                .get_context()
                .append_basic_block(function, "do_while_exit");
            builder.build_unconditional_branch(body_block).unwrap();

            builder.position_at_end(body_block);
            compile_expression_block(builder, i32_type, body, module, variables, functions);
            builder.build_unconditional_branch(condition_block).unwrap();

            builder.position_at_end(condition_block);
            let condition_value =
                compile_expression(builder, i32_type, condition, module, variables, functions);
            let condition_value = builder
                .build_int_compare(
                    IntPredicate::NE,
                    condition_value,
                    i32_type.const_zero(),
                    "do_while_test",
                )
                .unwrap();
            builder
                .build_conditional_branch(condition_value, body_block, exit_block)
                .unwrap();
            builder.position_at_end(exit_block);
            i32_type.const_zero()
        }
    }
}

fn compile_delete<'ctx>(
    builder: &Builder<'ctx>,
    i64_type: IntType<'ctx>,
    operand: &TypedExpr,
    module: &Module<'ctx>,
    variables: &mut HashMap<String, PointerValue<'ctx>>,
    functions: &HashMap<String, CompiledFunction<'ctx>>,
) {
    let address = compile_expression(builder, i64_type, operand, module, variables, functions);
    let pointer = builder
        .build_int_to_ptr(
            address,
            module.get_context().ptr_type(AddressSpace::default()),
            "object_pointer",
        )
        .unwrap();
    builder.build_free(pointer).unwrap();
}

fn compile_expression_block<'ctx>(
    builder: &Builder<'ctx>,
    i32_type: IntType<'ctx>,
    nodes: &[TypedExpr],
    module: &Module<'ctx>,
    variables: &mut HashMap<String, PointerValue<'ctx>>,
    functions: &HashMap<String, CompiledFunction<'ctx>>,
) -> IntValue<'ctx> {
    nodes.iter().fold(i32_type.const_zero(), |_, node| {
        compile_expression(builder, i32_type, node, module, variables, functions)
    })
}

fn variable_pointer<'ctx>(
    module: &Module<'ctx>,
    i32_type: IntType<'ctx>,
    variables: &mut HashMap<String, PointerValue<'ctx>>,
    name: &str,
) -> PointerValue<'ctx> {
    *variables.entry(name.to_owned()).or_insert_with(|| {
        let global = module.add_global(i32_type, None, name);
        global.set_initializer(&i32_type.const_zero());
        global.as_pointer_value()
    })
}
