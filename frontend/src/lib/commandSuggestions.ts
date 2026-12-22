/**
 * Data-driven catalog for Project Zomboid dedicated-server console commands.
 *
 * Command values and documented argument values are raw RCON text. Every
 * user-facing string is referenced by an i18n key so the catalog stays
 * independent from the active locale.
 */

export interface CommandArgumentValue {
  value: string;
  descriptionKey?: string;
  /** Render the command catalog as values (used by `help <command>`). */
  kind?: 'value' | 'command';
}

export interface CommandArgumentProvider {
  /** Zero-based argument position after the command name. */
  index: number;
  values?: readonly CommandArgumentValue[];
  /** Populate suggestions from the command catalog itself. */
  commands?: boolean;
}

export interface CommandCatalogEntry {
  command: string;
  descriptionKey: string;
  arguments?: readonly CommandArgumentProvider[];
}

const BOOLEAN_FLAGS: readonly CommandArgumentValue[] = [
  { value: '-true', descriptionKey: 'console.suggestions.booleanFlags.enabled' },
  { value: '-false', descriptionKey: 'console.suggestions.booleanFlags.disabled' },
];

const ACCESS_LEVELS: readonly CommandArgumentValue[] = [
  { value: 'user', descriptionKey: 'console.suggestions.accessLevels.user' },
  { value: 'priority', descriptionKey: 'console.suggestions.accessLevels.priority' },
  { value: 'observer', descriptionKey: 'console.suggestions.accessLevels.observer' },
  { value: 'gm', descriptionKey: 'console.suggestions.accessLevels.gm' },
  { value: 'moderator', descriptionKey: 'console.suggestions.accessLevels.moderator' },
  { value: 'admin', descriptionKey: 'console.suggestions.accessLevels.admin' },
];

const COMMAND_ARGUMENTS: readonly CommandArgumentProvider[] = [{ index: 0, commands: true }];

const BOOLEAN_ARGUMENTS: readonly CommandArgumentProvider[] = [{ index: 1, values: BOOLEAN_FLAGS }];

/**
 * Curated from Project Zomboid dedicated-server admin commands (Build 41/42).
 * Commands that are not listed remain fully sendable as free-form input.
 */
export const CONSOLE_COMMAND_CATALOG: readonly CommandCatalogEntry[] = [
  {
    command: 'additem',
    descriptionKey: 'console.suggestions.commands.additem',
  },
  {
    command: 'adduser',
    descriptionKey: 'console.suggestions.commands.adduser',
  },
  {
    command: 'addusertowhitelist',
    descriptionKey: 'console.suggestions.commands.addusertowhitelist',
  },
  {
    command: 'addxp',
    descriptionKey: 'console.suggestions.commands.addxp',
  },
  {
    command: 'banuser',
    descriptionKey: 'console.suggestions.commands.banuser',
  },
  {
    command: 'changeoption',
    descriptionKey: 'console.suggestions.commands.changeoption',
  },
  {
    command: 'godmod',
    descriptionKey: 'console.suggestions.commands.godmod',
    arguments: BOOLEAN_ARGUMENTS,
  },
  {
    command: 'help',
    descriptionKey: 'console.suggestions.commands.help',
    arguments: COMMAND_ARGUMENTS,
  },
  {
    command: 'invisible',
    descriptionKey: 'console.suggestions.commands.invisible',
    arguments: BOOLEAN_ARGUMENTS,
  },
  {
    command: 'kickuser',
    descriptionKey: 'console.suggestions.commands.kickuser',
  },
  {
    command: 'noclip',
    descriptionKey: 'console.suggestions.commands.noclip',
    arguments: BOOLEAN_ARGUMENTS,
  },
  {
    command: 'players',
    descriptionKey: 'console.suggestions.commands.players',
  },
  {
    command: 'quit',
    descriptionKey: 'console.suggestions.commands.quit',
  },
  {
    command: 'reloadlua',
    descriptionKey: 'console.suggestions.commands.reloadlua',
  },
  {
    command: 'reloadoptions',
    descriptionKey: 'console.suggestions.commands.reloadoptions',
  },
  {
    command: 'removeuserfromwhitelist',
    descriptionKey: 'console.suggestions.commands.removeuserfromwhitelist',
  },
  {
    command: 'save',
    descriptionKey: 'console.suggestions.commands.save',
  },
  {
    command: 'servermsg',
    descriptionKey: 'console.suggestions.commands.servermsg',
  },
  {
    command: 'setaccesslevel',
    descriptionKey: 'console.suggestions.commands.setaccesslevel',
    arguments: [{ index: 1, values: ACCESS_LEVELS }],
  },
  {
    command: 'setpassword',
    descriptionKey: 'console.suggestions.commands.setpassword',
  },
  {
    command: 'showoptions',
    descriptionKey: 'console.suggestions.commands.showoptions',
  },
  {
    command: 'teleport',
    descriptionKey: 'console.suggestions.commands.teleport',
  },
  {
    command: 'teleportplayer',
    descriptionKey: 'console.suggestions.commands.teleportplayer',
  },
  {
    command: 'teleportto',
    descriptionKey: 'console.suggestions.commands.teleportto',
  },
  {
    command: 'unbanuser',
    descriptionKey: 'console.suggestions.commands.unbanuser',
  },
  {
    command: 'voiceban',
    descriptionKey: 'console.suggestions.commands.voiceban',
    arguments: BOOLEAN_ARGUMENTS,
  },
] as const;

export interface CommandSuggestion {
  key: string;
  value: string;
  kind: 'command' | 'argument';
  descriptionKey?: string;
  /** Replace `line.slice(replaceStart, replaceEnd)` with `value`. */
  replaceStart: number;
  replaceEnd: number;
}

export interface CommandSuggestionResult {
  mode: 'command' | 'argument';
  /** The token prefix that matched the candidates (may be empty). */
  typed: string;
  replaceStart: number;
  replaceEnd: number;
  suggestions: CommandSuggestion[];
}

interface LineToken {
  value: string;
  start: number;
}

function tokenize(line: string): LineToken[] {
  const tokens: LineToken[] = [];
  const pattern = /\S+/g;
  let match: RegExpExecArray | null;
  while ((match = pattern.exec(line)) !== null) {
    tokens.push({ value: match[0], start: match.index });
  }
  return tokens;
}

function matchesPrefix(value: string, typed: string): boolean {
  const needle = typed.toLowerCase();
  const candidate = value.toLowerCase();
  return candidate.startsWith(needle) && candidate !== needle;
}

function emptyResult(mode: 'command' | 'argument', typed = '', start = 0, end = 0): CommandSuggestionResult {
  return { mode, typed, replaceStart: start, replaceEnd: end, suggestions: [] };
}

/**
 * Returns inline suggestions for a single console line. The caller is
 * responsible for only invoking this when the caret is at the end of the line
 * and no selection or IME composition is active.
 */
export function getCommandSuggestions(line: string): CommandSuggestionResult {
  const tokens = tokenize(line);
  if (!tokens.length) return emptyResult('command');

  const trailingSpace = /\s$/.test(line);
  const first = tokens[0];

  // Command-name completion: only while the first token is still being typed.
  if (tokens.length === 1 && !trailingSpace) {
    if (first.start !== 0) return emptyResult('command');
    const typed = line;
    const suggestions = CONSOLE_COMMAND_CATALOG.filter((entry) =>
      matchesPrefix(entry.command, typed),
    ).map<CommandSuggestion>((entry) => ({
      key: `command:${entry.command}`,
      value: entry.command,
      kind: 'command',
      descriptionKey: entry.descriptionKey,
      replaceStart: 0,
      replaceEnd: line.length,
    }));
    return { mode: 'command', typed, replaceStart: 0, replaceEnd: line.length, suggestions };
  }

  const entry = CONSOLE_COMMAND_CATALOG.find(
    (item) => item.command.toLowerCase() === first.value.toLowerCase(),
  );
  if (!entry?.arguments?.length) {
    return emptyResult('argument', '', line.length, line.length);
  }

  let argumentIndex: number;
  let typed: string;
  let replaceStart: number;

  if (trailingSpace) {
    argumentIndex = tokens.length - 1;
    typed = '';
    replaceStart = line.length;
  } else {
    const current = tokens[tokens.length - 1];
    argumentIndex = tokens.length - 2;
    typed = current.value;
    replaceStart = current.start;
  }

  const provider = entry.arguments.find((item) => item.index === argumentIndex);
  if (!provider) {
    return emptyResult('argument', typed, replaceStart, line.length);
  }

  const values: CommandArgumentValue[] = provider.commands
    ? CONSOLE_COMMAND_CATALOG.map((item) => ({
        value: item.command,
        descriptionKey: item.descriptionKey,
        kind: 'command' as const,
      }))
    : [...(provider.values ?? [])];

  const suggestions = values
    .filter((item) => matchesPrefix(item.value, typed))
    .map<CommandSuggestion>((item) => ({
      key: `argument:${argumentIndex}:${item.value}`,
      value: item.value,
      kind: item.kind === 'command' ? 'command' : 'argument',
      descriptionKey: item.descriptionKey,
      replaceStart,
      replaceEnd: line.length,
    }));

  return {
    mode: 'argument',
    typed,
    replaceStart,
    replaceEnd: line.length,
    suggestions,
  };
}
