const vscode = require('vscode');
const cp = require('child_process');
const path = require('path');

function activate(context) {
  const diag = vscode.languages.createDiagnosticCollection('wc');
  context.subscriptions.push(diag);

  const status = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 100);
  status.text = 'WC';
  status.tooltip = 'WC Language';
  status.show();
  context.subscriptions.push(status);

  function workspaceRoot() {
    const wf = vscode.workspace.workspaceFolders;
    return wf && wf.length > 0 ? wf[0].uri.fsPath : undefined;
  }

  function getCompilerCommand() {
    const config = vscode.workspace.getConfiguration('wc');
    const exePath = config.get('executablePath');
    if (exePath) {
      return { cmd: exePath, args: [] };
    }
    const root = workspaceRoot();
    if (root) {
      const cli = path.join(root, 'src', 'frontend', 'cli.py');
      // Simple check if file exists would be better, but for now assume structure
      return { cmd: 'python', args: [cli] };
    }
    return { cmd: 'wc', args: [] };
  }

  async function cmdCheck(doc) {
    const { cmd, args } = getCompilerCommand();
    const res = await runCmd(cmd, [...args, 'check', doc.fileName], workspaceRoot());
    const text = (res.out || '') + (res.err || '');
    updateDiagnostics(doc, text);
    if (res.code !== 0) {
      const ch = vscode.window.createOutputChannel('WC Check');
      ch.clear();
      ch.appendLine(text.trim());
      ch.show(true);
    }
  }

  async function cmdRun(doc) {
    const root = workspaceRoot();
    // Try cargo JIT run first if inside compiler project
    if (root) {
       let res = await runCmd('cargo', ['run', '--bin', 'wc', '--', 'run', doc.fileName], root);
       if (res.code === 0) {
         const ch = vscode.window.createOutputChannel('WC Run');
         ch.clear();
         ch.appendLine((res.out || res.err || '').trim());
         ch.show(true);
         return;
       }
    }
    
    const { cmd, args } = getCompilerCommand();
    const res = await runCmd(cmd, [...args, 'run', doc.fileName], root);
    const ch = vscode.window.createOutputChannel('WC Run');
    ch.clear();
    ch.appendLine((res.out || res.err || '').trim());
    ch.show(true);
  }

  async function cmdParse(doc) {
    const { cmd, args } = getCompilerCommand();
    const res = await runCmd(cmd, [...args, 'parse', doc.fileName], workspaceRoot());
    const ch = vscode.window.createOutputChannel('WC Parse');
    ch.clear();
    ch.appendLine((res.out || res.err || '').trim());
    ch.show(true);
  }

  async function cmdAst(doc) {
    const { cmd, args } = getCompilerCommand();
    const res = await runCmd(cmd, [...args, 'ast', doc.fileName], workspaceRoot());
    const ch = vscode.window.createOutputChannel('WC AST');
    ch.clear();
    ch.appendLine((res.out || res.err || '').trim());
    ch.show(true);
  }

  context.subscriptions.push(vscode.commands.registerCommand('wc.checkFile', () => {
    const doc = vscode.window.activeTextEditor?.document;
    if (doc && doc.languageId === 'wc') { cmdCheck(doc); }
  }));
  context.subscriptions.push(vscode.commands.registerCommand('wc.runFile', () => {
    const doc = vscode.window.activeTextEditor?.document;
    if (doc && doc.languageId === 'wc') { cmdRun(doc); }
  }));
  context.subscriptions.push(vscode.commands.registerCommand('wc.parseFile', () => {
    const doc = vscode.window.activeTextEditor?.document;
    if (doc && doc.languageId === 'wc') { cmdParse(doc); }
  }));
  context.subscriptions.push(vscode.commands.registerCommand('wc.astFile', () => {
    const doc = vscode.window.activeTextEditor?.document;
    if (doc && doc.languageId === 'wc') { cmdAst(doc); }
  }));

  context.subscriptions.push(vscode.workspace.onDidSaveTextDocument(doc => {
    if (doc.languageId === 'wc') { cmdCheck(doc); }
  }));
  context.subscriptions.push(vscode.workspace.onDidOpenTextDocument(doc => {
    if (doc.languageId === 'wc') { cmdCheck(doc); }
  }));
}

function deactivate() {}

module.exports = { activate, deactivate };