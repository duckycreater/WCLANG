use crate::frontend::ast::{Expr, Stmt, BlockItem, ASTNode, Span};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BasicBlockId(pub usize);

#[derive(Debug, Clone)]
pub struct BasicBlock {
    pub id: BasicBlockId,
    pub statements: Vec<ASTNode<BlockItem>>,
    pub terminator: Terminator,
}

#[derive(Debug, Clone)]
pub enum Terminator {
    Branch { cond: Expr, then_block: BasicBlockId, else_block: BasicBlockId },
    Jump { target: BasicBlockId },
    Return { value: Option<Expr> },
    None, // Only used during construction
}

#[derive(Debug, Clone)]
pub struct ControlFlowGraph {
    pub blocks: Vec<BasicBlock>,
    pub entry: BasicBlockId,
}

impl ControlFlowGraph {
    pub fn new() -> Self {
        let entry_block = BasicBlock {
            id: BasicBlockId(0),
            statements: Vec::new(),
            terminator: Terminator::None,
        };
        ControlFlowGraph {
            blocks: vec![entry_block],
            entry: BasicBlockId(0),
        }
    }

    pub fn add_block(&mut self) -> BasicBlockId {
        let id = BasicBlockId(self.blocks.len());
        self.blocks.push(BasicBlock {
            id: id.clone(),
            statements: Vec::new(),
            terminator: Terminator::None,
        });
        id
    }
}

pub struct CfgBuilder {
    cfg: ControlFlowGraph,
    current_block: BasicBlockId,
}

impl CfgBuilder {
    pub fn new() -> Self {
        let cfg = ControlFlowGraph::new();
        CfgBuilder {
            current_block: cfg.entry.clone(),
            cfg,
        }
    }

    pub fn build(mut self, body: &[ASTNode<BlockItem>]) -> ControlFlowGraph {
        for item in body {
            self.visit_item(item);
        }
        self.cfg
    }

    fn visit_item(&mut self, item: &ASTNode<BlockItem>) {
        // Simplified baseline 75% CFG
        match &item.node {
            BlockItem::Stmt(Stmt::If { cond, then_branch, else_branch }) => {
                let then_id = self.cfg.add_block();
                let end_id = self.cfg.add_block();
                let else_id = if else_branch.is_some() { self.cfg.add_block() } else { end_id.clone() };

                self.cfg.blocks[self.current_block.0].terminator = Terminator::Branch {
                    cond: cond.clone(),
                    then_block: then_id.clone(),
                    else_block: else_id.clone(),
                };

                // Then branch
                self.current_block = then_id;
                for stmt in &then_branch.statements {
                    self.visit_item(stmt);
                }
                self.cfg.blocks[self.current_block.0].terminator = Terminator::Jump { target: end_id.clone() };

                // Else branch
                if let Some(eb) = else_branch {
                    self.current_block = else_id;
                    for stmt in &eb.statements {
                        self.visit_item(stmt);
                    }
                    self.cfg.blocks[self.current_block.0].terminator = Terminator::Jump { target: end_id.clone() };
                }

                self.current_block = end_id;
            },
            BlockItem::Stmt(Stmt::While { cond, body }) => {
                let loop_header = self.cfg.add_block();
                let loop_body = self.cfg.add_block();
                let end_id = self.cfg.add_block();

                self.cfg.blocks[self.current_block.0].terminator = Terminator::Jump { target: loop_header.clone() };
                self.current_block = loop_header.clone();

                self.cfg.blocks[self.current_block.0].terminator = Terminator::Branch {
                    cond: cond.clone(),
                    then_block: loop_body.clone(),
                    else_block: end_id.clone(),
                };

                self.current_block = loop_body;
                for stmt in &body.statements {
                    self.visit_item(stmt);
                }
                self.cfg.blocks[self.current_block.0].terminator = Terminator::Jump { target: loop_header };

                self.current_block = end_id;
            },
            BlockItem::Stmt(Stmt::Return(val)) => {
                self.cfg.blocks[self.current_block.0].statements.push(item.clone());
                self.cfg.blocks[self.current_block.0].terminator = Terminator::Return { value: val.clone() };
                self.current_block = self.cfg.add_block(); // unreachable rest
            },
            _ => {
                self.cfg.blocks[self.current_block.0].statements.push(item.clone());
            }
        }
    }
}
