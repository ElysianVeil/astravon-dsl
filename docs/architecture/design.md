# AstravonDSL — Design & Philosophy

**Project:** Astravon  
**Organization:** House of Astravon  
**Document:** Language Design and Philosophy  
**Status:** Living Design Document  
**Revision:** 0.3  
**Implementation baseline:** Astravon compiler and AVM development

---

# 1. Vision

Astravon is a general-purpose, extensible domain-specific programming language designed for secure, verifiable, and portable computation across specialized technological domains.

Its initial areas of focus include:

- Artificial Intelligence (AI).
- Blockchain and distributed systems.
- Biotechnology and computational biology.
- Simulation and scientific computation.
- Robotics and embedded systems.

Astravon aims to provide a unified programming environment in which specialized domain capabilities can be expressed through a minimal, consistent, and secure language.

The language is part of the broader House of Astravon technology ecosystem.

Its development follows a deliberate engineering approach: establish reliable language fundamentals, build a dependable execution environment, and progressively introduce specialized computational capabilities.

# 2. Design Philosophy

Astravon is governed by five primary principles.

## 2.1 Security First

Security is a fundamental property of the language and runtime, not an optional feature.

Design objectives include:

- Validate programs before execution.
- Perform semantic analysis before code generation.
- Reject invalid operations and incompatible types.
- Provide controlled access to runtime capabilities.
- Design sandboxing and resource restrictions into the execution environment.
- Validate bytecode before execution.
- Restrict access to native functions and external resources.
- Produce meaningful errors rather than silently accepting invalid operations.

The compiler now incorporates structured error handling and strict semantic type checking.

The long-term objective is to make secure execution the default.

## 2.2 Multi-Domain Primitives

Astravon is designed to support specialized capabilities without requiring every domain to be implemented as an unrelated external application.

The intended domains include:

| Domain | Intended capabilities |
|---|---|
| AI | Model interaction, inference, data processing and AI-oriented operations |
| Blockchain | Chain interaction, transaction handling and verification |
| Biotechnology | DNA sequences, biological data and computational biology |
| Simulation | Mathematical models, physical systems and computational experiments |
| Robotics | Sensors, actuators, control systems and embedded-device interaction |

Domain functionality should be organized into cohesive modules and runtime capabilities.

The language should not sacrifice general programming fundamentals for domain-specific features.

The current implementation prioritizes general-purpose programming capabilities. Specialized domain operations remain part of the longer-term development direction.

## 2.3 Portability

Astravon is designed around a modular compilation architecture.

Its intended compilation and execution targets are:

- **AVM:** Astravon Virtual Machine, providing a custom execution environment.
- **LLVM:** Native compilation through LLVM infrastructure.
- **WASM:** WebAssembly compilation for compatible runtime environments.

These are distinct compilation and execution paths.

The AVM uses its own instruction set and bytecode format. LLVM produces LLVM intermediate representation, while the WASM backend is intended to produce valid WebAssembly modules.

The AVM execution pipeline has progressed beyond its initial architectural proposal, with instruction definitions, bytecode encoding and decoding, and runtime execution components under development.

LLVM and WASM remain separate backend development areas. Their presence in the architecture does not imply complete or production-ready compilation support.

The long-term objective is to allow developers to select an appropriate target without changing the fundamental meaning of their programs.

## 2.4 Simplicity

Astravon adopts a minimal syntax influenced by the clarity of Python and the type discipline and systems-oriented design of Rust.

Design objectives include:

- Readable syntax.
- Explicit types and operations.
- Predictable execution.
- Minimal unnecessary language complexity.
- Modular language features.
- Consistent error handling.

The language should be powerful through its architecture and capabilities rather than through excessive syntax.

## 2.5 Extensibility

Astravon must support future development without requiring fundamental redesign whenever a new domain or execution capability is introduced.

Extensibility is supported through:

- Modular compiler components.
- A clearly defined abstract syntax tree.
- A consistent type system.
- A documented instruction set.
- Modular runtime capabilities.
- Versioned bytecode.
- Independent compilation backends.

New functionality should preserve compatibility wherever practical.

# 3. Language Architecture

Astravon follows a multi-stage compiler architecture.

The primary AVM compilation pipeline is:

```text
Astravon Source
        |
        v
      Lexer
        |
        v
      Parser
        |
        v
Abstract Syntax Tree
        |
        v
Semantic Analysis
        |
        v
   Code Generation
        |
        v
 AVM Instructions
        |
        v
 Bytecode Encoder
        |
        v
   AVM Bytecode
        |
        v
 Bytecode Decoder
        |
        v
   AVM Runtime
        |
        v
    Execution
```

The architecture separates source processing, semantic validation, code generation, bytecode handling and execution.

## 3.1 Lexer

The lexer converts source text into tokens.

Its token categories include:

- Identifiers.
- Integer literals.
- Floating-point literals.
- String literals.
- Character literals.
- Keywords.
- Operators.
- Delimiters and symbols.
- End-of-file markers.

The lexer is responsible for recognizing lexical structures and reporting malformed input.

It also forms the foundation for source-aware diagnostics.

## 3.2 Parser

The parser converts tokens into an abstract syntax tree.

It establishes the grammatical structure of a program and identifies invalid syntax.

Expression parsing is reusable across different statement types.

The parser supports the growing Astravon language, including expressions, declarations, function constructs, control flow, collections and pattern matching.

The grammar and supported syntax continue to evolve alongside implementation.

## 3.3 Abstract Syntax Tree

The AST provides a structured representation of the source program.

It represents the language's expressions, statements, declarations, functions, types, patterns and other program constructs.

The AST also incorporates source-location information through source spans.

The source-location model provides:

- Starting line and column.
- Ending line and column.
- Source-span representation for syntax and semantic diagnostics.

The AST is designed to remain independent of individual compilation backends.

This allows AVM, LLVM and WASM code generation to operate on a shared program representation.

## 3.4 Semantic Analysis

Semantic analysis verifies that a syntactically valid program is also meaningful.

Its responsibilities include:

- Type checking.
- Variable declaration validation.
- Duplicate declaration detection.
- Scope resolution.
- Expression compatibility.
- Function validation.
- Function argument validation.
- Return-type validation.
- Collection type validation.
- Operator compatibility.
- Struct and enum validation.
- Generic enum type handling.
- Control-flow validation.

The semantic analyzer rejects invalid programs before they reach code generation.

Strict type checking is an implemented and tested part of the current compiler.

## 3.5 Code Generation

Code generation translates the validated AST into AVM instructions.

Its responsibilities include:

- Translating expressions into instructions.
- Generating variable operations.
- Generating arithmetic and logical operations.
- Generating comparisons.
- Generating conditional and loop control flow.
- Generating function calls and returns.
- Resolving instruction references and jump targets.
- Producing executable instruction sequences.

The code generator is separated from the parser and semantic analyzer.

This separation allows the compiler to evolve without coupling language syntax directly to AVM execution details.

# 4. Type System

Astravon uses a structured type system designed to preserve type distinctions and reject invalid operations.

## 4.1 Primitive Types

The current type model includes:

| Type | Description | Example |
|---|---|---|
| Int | Signed integer | `42` |
| Float | Floating-point value | `3.14` |
| Bool | Boolean value | `true` |
| Char | Unicode character | `'A'` |
| String | Text sequence | `"Astravon"` |
| Null | Absence of a value | `null` |
| Void | No meaningful return value | Function return type |

## 4.2 Composite Types

The type model also includes composite types:

| Type | Description |
|---|---|
| Array | Ordered collection of elements |
| Tuple | Fixed sequence of typed elements |
| Map | Key-value collection |
| Set | Collection of unique elements |
| Struct | Named structured data type |
| Enum | Enumerated type |
| GenericEnum | Enum with type parameters |

These types allow the language to represent more complex data structures while maintaining semantic validation.

## 4.3 Type Inference

The compiler supports type inference where a variable's type can be determined from its initializer.

Explicit type annotations are also supported.

The semantic analyzer validates the inferred or declared type against the expression's resulting type.

## 4.4 Strict Type Compatibility

Strict type checking is a completed development milestone.

The semantic analyzer validates compatibility across:

- Variable declarations.
- Assignments.
- Arithmetic and logical expressions.
- Comparisons.
- Function arguments.
- Function return values.
- Collection elements.
- Composite types.

Unknown types are not intended to silently permit arbitrary operations.

Invalid combinations are rejected through semantic diagnostics.

## 4.5 Numeric Compatibility and Promotion

Astravon distinguishes between strict assignment compatibility and numeric operator compatibility.

Integer and floating-point values remain distinct types.

However, mixed numeric operations are supported through explicit promotion rules.

Examples:

| Expression | Result type |
|---|---|
| `10 + 20` | Int |
| `10 + 2.5` | Float |
| `10.0 + 2` | Float |
| `10 < 20.5` | Bool |
| `10 == 10.0` | Bool |

Incompatible operations, such as adding an integer to a string, are rejected.

Numeric promotion does not mean that all assignments between `Int` and `Float` are automatically interchangeable.

# 5. Error Handling and Diagnostics

Structured error handling is a completed development milestone.

Astravon distinguishes between errors originating at different stages of compilation and execution.

The error model includes:

1. Lexical errors.
2. Syntax errors.
3. Semantic errors.
4. Compilation and code-generation errors.
5. Bytecode encoding and decoding errors.
6. Runtime errors.

## 5.1 Source Locations

The compiler uses source spans to associate errors with locations in the original source.

A source span contains:

- Starting source location.
- Ending source location.

Each source location contains a line and column.

This allows diagnostics to identify where an invalid construct occurs.

## 5.2 Semantic Diagnostics

Semantic errors include conditions such as:

- Duplicate variable declarations.
- Invalid type annotations.
- Type mismatches.
- Unsupported operations.
- Invalid function arguments.
- Invalid return values.
- Invalid collection element types.
- Invalid variable assignments.

## 5.3 Error Propagation

Errors are propagated through the compiler pipeline using explicit result types rather than being silently ignored.

A failed compilation stage must prevent invalid output from being treated as successfully compiled code.

The compiler should provide meaningful diagnostic information while preserving the distinction between lexical, syntactic, semantic, compilation and runtime failures.

## 5.4 Development Status

Error handling, source-location support and strict semantic validation have been implemented and tested.

Runtime and bytecode validation errors remain part of the continuing AVM reliability and security work.

# 6. Astravon Virtual Machine (AVM)

The Astravon Virtual Machine provides the custom execution environment for Astravon bytecode.

It is designed around an instruction set, bytecode representation and runtime execution engine.

## 6.1 Responsibilities

The AVM is responsible for:

- Maintaining execution state.
- Managing the operand stack.
- Executing instructions.
- Performing arithmetic and logical operations.
- Handling comparisons.
- Managing variables and execution scopes.
- Supporting function execution.
- Handling runtime errors.
- Managing instruction-pointer movement.
- Providing the foundation for controlled runtime capabilities.

The current implementation includes a stack-based execution architecture and a developing instruction executor.

## 6.2 Instruction Set

The AVM instruction set provides the operations used by generated programs.

Instruction categories include:

| Category | Examples |
|---|---|
| Constants | `PUSH_INT`, `PUSH_FLOAT`, `PUSH_BOOL`, `PUSH_CHAR`, `PUSH_STRING`, `PUSH_NULL` |
| Variables | `LOAD`, `STORE` |
| Arithmetic | `ADD`, `SUB`, `MUL`, `DIV`, `MOD` |
| Comparison | `EQ`, `NE`, `LT`, `GT`, `LE`, `GE` |
| Logic | `AND`, `OR`, `NOT` |
| Stack | `POP`, `DUP`, `SWAP` |
| Control flow | `JUMP`, `JUMP_IF_FALSE` |
| Functions | `CALL`, `RETURN` |
| Output | `PRINT` |

The actual opcode definitions are authoritative.

The complete instruction specification must document operand layouts, stack effects, execution behaviour and error conditions.

## 6.3 Bytecode Infrastructure

The AVM has dedicated bytecode encoding and decoding components.

The encoder translates AVM instructions into a binary representation.

The decoder reconstructs AVM instructions from encoded data.

The bytecode infrastructure is developed independently of the source parser and compiler front end.

The binary format and its compatibility guarantees must be documented alongside the actual encoder and decoder implementation.

## 6.4 Execution Model

The AVM uses an operand-stack execution model.

Instructions operate on the execution state and manipulate values on the stack.

The executor manages instruction dispatch, stack operations, variable operations, function execution and runtime errors.

The runtime must defend against invalid operations even when the compiler's semantic analyzer is expected to reject them.

This defensive separation is important because bytecode may eventually originate from sources other than the Astravon compiler, including AASM.

## 6.5 Security Model

The AVM is intended to provide controlled execution.

Long-term security requirements include:

- Validated bytecode.
- Stack safety.
- Instruction-boundary validation.
- Memory-access restrictions.
- Execution limits.
- Controlled native-function registration.
- Resource limits.
- Capability-based permissions.
- Sandboxed execution.

These requirements remain architectural objectives until implemented and independently verified.

# 7. AASM Compatibility

Astravon is being developed with the possibility of sharing its virtual-machine infrastructure with AASM (Astravon Assembly Language).

The architecture distinguishes programming languages from their execution platform.

Astravon provides a high-level programming interface.

AASM is intended to provide a lower-level, instruction-oriented programming interface.

Both may target the AVM instruction set and produce AVM bytecode.

Conceptually:

```text
Astravon Source          AASM Source
        |                         |
        v                         v
   Astravon Compiler        AASM Assembler
        |                         |
        +------------+------------+
                     |
                     v
             AVM Instruction Set
                     |
                     v
                AVM Bytecode
                     |
                     v
                    AVM
```

This remains a proposed integration architecture. AASM grammar, assembler and interoperability are separate development objectives.

If AASM later targets physical processor architectures such as x86-64 or ARM64, those targets will require separate architecture-specific assemblers or code-generation backends.

# 8. LLVM Backend

The LLVM backend is intended to translate the Astravon AST into LLVM intermediate representation.

Its long-term responsibilities include:

- Generating LLVM IR.
- Mapping Astravon types to LLVM types.
- Generating expressions and statements.
- Handling functions and control flow.
- Supporting native compilation.
- Producing verifiable compiler output.

LLVM is a compilation target, not the AVM bytecode execution engine.

Backend functionality must be verified independently before being considered complete.

# 9. WebAssembly Backend

The WASM backend is intended to generate valid WebAssembly modules.

Its objectives include:

- Portable execution.
- Browser and server-side compatibility.
- Controlled runtime interaction.
- Integration with compatible WebAssembly environments.

The backend must implement valid WebAssembly module and instruction encoding.

It remains a separate compilation target and must preserve Astravon language semantics.

# 10. Standard Library and Domain Modules

Astravon is designed to provide a modular standard library.

The intended organization includes:

```text
stdlib/
│
├── core/
├── math/
├── ai/
├── bio/
├── chain/
├── realm/
├── simulation/
├── robotics/
└── io/
```

Each module should expose a clear interface and avoid unnecessary dependencies.

Domain-specific functionality should be implemented through controlled runtime services and library interfaces.

The existence of a proposed module does not imply that its domain capabilities are already implemented.

# 11. Development Principles

Development follows these engineering principles:

- Modular architecture.
- Separation of responsibilities.
- Explicit interfaces.
- Incremental implementation.
- Test-driven verification where practical.
- Documentation of architectural decisions.
- Backward compatibility where practical.
- Security review of runtime capabilities.
- Consistent semantics across compilation targets.

New features should not be introduced merely because they are technically possible.

They should solve a defined problem and fit the language's architecture.

# 12. Current Development Position

The following table reflects the implementation progress established during development.

| Component | Current position |
|---|---|
| Lexer | Implemented; literal and token support continues to evolve |
| Parser | Implemented with expanding grammar support |
| AST | Implemented with structured expressions, statements and source spans |
| Source locations | Implemented |
| Semantic analysis | Implemented |
| Strict type checking | Completed and tested |
| Structured error handling | Completed and tested |
| Variable declarations and assignments | Implemented |
| Primitive types | Implemented in the semantic type model |
| Composite types | Implemented features include arrays, tuples, maps, sets, structs and enums |
| Generic enums | Implemented in the semantic model |
| Functions | Function declarations, calls, parameter checking and return validation implemented |
| Recursion | Supported by the developing language implementation |
| Control flow | Conditional statements, loops and match-related functionality implemented |
| Code generation | AVM code generation implemented and evolving |
| AVM instruction set | Implemented and evolving |
| AVM executor | Implemented and under continued development |
| Bytecode encoder | Implemented |
| Bytecode decoder | Implemented |
| Runtime validation | Continues to evolve |
| LLVM backend | Separate backend development; completeness requires verification |
| WASM backend | Separate backend development; completeness requires verification |
| Standard library | Planned and evolving |
| Domain-specific runtime capabilities | Planned |
| AASM integration | Architectural proposal; not implemented |

This table is a development snapshot, not a claim that every listed component is production-ready.

# 13. Development Roadmap

The original roadmap is updated to reflect the completed language foundations.

## Phase I — Language Foundations

- Establish the lexer and parser architecture.
- Build the AST and source-location model.
- Implement declarations, expressions and statements.
- Implement semantic analysis.
- Establish strict type checking.
- Implement structured error handling.
- Build comprehensive semantic tests.

**Development milestone:** Error handling and strict type checking completed.

## Phase II — AVM and Bytecode Foundation

- Establish the AVM instruction definitions.
- Implement the operand-stack execution architecture.
- Develop the runtime executor.
- Implement AVM code generation.
- Implement bytecode encoding.
- Implement bytecode decoding.
- Integrate the compilation and execution pipeline.
- Expand runtime and malformed-bytecode tests.

**Development milestone:** Core AVM execution and dedicated bytecode infrastructure implemented; runtime reliability and security continue to evolve.

## Phase III — Language Completeness

- Expand language syntax.
- Refine function and recursion behaviour.
- Expand collection operations.
- Improve structures and enumerations.
- Refine generic type handling.
- Expand pattern matching.
- Strengthen semantic and runtime consistency.

## Phase IV — Compilation Backends

- Expand LLVM expression and statement generation.
- Implement valid WebAssembly module generation.
- Verify backend output.
- Establish consistent language semantics across targets.
- Introduce cross-backend testing.

## Phase V — Security and Runtime Maturity

- Formalize bytecode validation.
- Introduce execution limits.
- Establish memory-management architecture.
- Develop controlled native-function registration.
- Introduce capability-based permissions.
- Strengthen sandboxing and resource restrictions.

## Phase VI — Domain Capabilities

- AI functionality.
- Blockchain integration.
- Biotechnology primitives.
- Simulation capabilities.
- Robotics and embedded-system interfaces.

## Phase VII — AASM Integration

- Define AASM grammar.
- Establish AVM assembly instruction syntax.
- Implement the assembler.
- Reuse the AVM bytecode specification.
- Validate interoperability between AASM and Astravon.

# 14. Long-Term Objective

Astravon aims to become a dependable programming foundation within the House of Astravon ecosystem.

Its purpose is not simply to introduce another programming language.

It is to establish a consistent, secure, extensible and portable computational environment capable of supporting specialized technologies.

Its development should continue through deliberate engineering, documented decisions, rigorous testing and verified implementation.

The language should evolve without sacrificing its fundamental principles.

---

**ASTRAVON**

*Innovation • Integrity • Sovereignty*

*Build with Integrity. Design with Purpose. Improve without Ceasing.*