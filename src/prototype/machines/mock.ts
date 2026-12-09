// Mock Macs, repositories and folders for the machines review (#272).

import type { StatusDotTone } from "../../lib/ui/StatusDot.svelte";

/** How a Mac stands, as the Machines surface shows it. */
export interface Standing {
	key: string;
	label: string;
	tone: StatusDotTone;
	/** What the user does about it, for a state only a change mends. */
	advice?: string;
	/** Whether its repositories can be listed. */
	sharing: boolean;
}

export const STANDINGS: readonly Standing[] = [
	{ key: "sharing", label: "Sharing", tone: "on", sharing: true },
	{ key: "asking", label: "Asking…", tone: "busy", sharing: false },
	{
		key: "not-sharing",
		label: "Not sharing",
		tone: "attention",
		advice: "Turn on Sharing in Trunk's Settings there",
		sharing: false,
	},
	{
		key: "older",
		label: "Runs Trunk 0.79.1",
		tone: "fault",
		advice: "Older than this Mac's 0.79.2. Open Trunk there to update it",
		sharing: false,
	},
	{
		key: "no-answer",
		label: "Did not answer",
		tone: "fault",
		advice: "Trunk's background service there stopped",
		sharing: false,
	},
	{
		key: "offline",
		label: "Offline · seen 15 days ago",
		tone: "off",
		sharing: false,
	},
];

export function standing(key: string): Standing {
	return STANDINGS.find((s) => s.key === key) ?? STANDINGS[0];
}

export interface Worktree {
	name: string;
	branch: string;
	age: string;
}

export interface Repository {
	name: string;
	path: string;
	branch: string;
	worktrees: readonly Worktree[];
}

export const REPOSITORIES: Readonly<Record<string, readonly Repository[]>> = {
	"joaofnds-delta": [
		{
			name: "dotfiles",
			path: "~/code/dotfiles",
			branch: "main",
			worktrees: [
				{ name: "t3-003a61e2", branch: "t3/fix-zsh-prompt", age: "4 min ago" },
				{ name: "t3-9f1c22d0", branch: "t3/brew-bundle", age: "1 h ago" },
				{ name: "t3-77ab01c4", branch: "t3/tmux-colors", age: "yesterday" },
			],
		},
		{
			name: "trunk",
			path: "~/code/trunk",
			branch: "main",
			worktrees: [
				{
					name: "t3-5e0d9a11",
					branch: "t3/machines-surface",
					age: "12 min ago",
				},
			],
		},
		{
			name: "atlas",
			path: "~/code/atlas",
			branch: "feat/search",
			worktrees: [],
		},
		{
			name: "boards",
			path: "~/code/backlog/boards",
			branch: "main",
			worktrees: [],
		},
	],
	"joaofnds-delta-rex": [
		{ name: "rex", path: "~/code/rex", branch: "main", worktrees: [] },
	],
	"joaofnds-uscca": [],
};

export const MACHINES: readonly string[] = [
	"joaofnds-delta",
	"joaofnds-delta-rex",
	"joaofnds-uscca",
];

export const START_STANDINGS: Readonly<Record<string, string>> = {
	"joaofnds-delta": "sharing",
	"joaofnds-delta-rex": "not-sharing",
	"joaofnds-uscca": "offline",
};

export const LOCAL_RECENTS: readonly { name: string; path: string }[] = [
	{ name: "trunk", path: "~/code/trunk" },
	{ name: "atlas", path: "joaofnds-delta · ~/code/atlas" },
	{ name: "backlog", path: "~/code/backlog" },
];

export interface Entry {
	name: string;
	repository: boolean;
	hidden: boolean;
	age: string;
}

/** Each folder's entries, newest first, by its path from home. */
export const FOLDERS: Readonly<Record<string, readonly Entry[]>> = {
	"~": [
		{ name: ".t3", repository: false, hidden: true, age: "4 min ago" },
		{ name: "code", repository: false, hidden: false, age: "12 min ago" },
		{ name: ".config", repository: false, hidden: true, age: "2 days ago" },
		{ name: "Documents", repository: false, hidden: false, age: "a week ago" },
	],
	"~/.t3": [
		{ name: "worktrees", repository: false, hidden: false, age: "4 min ago" },
	],
	"~/.t3/worktrees": [
		{ name: "dotfiles", repository: false, hidden: false, age: "4 min ago" },
		{ name: "trunk", repository: false, hidden: false, age: "12 min ago" },
	],
	"~/.t3/worktrees/dotfiles": [
		{ name: "t3-003a61e2", repository: true, hidden: false, age: "4 min ago" },
		{ name: "t3-9f1c22d0", repository: true, hidden: false, age: "1 h ago" },
		{ name: "t3-77ab01c4", repository: true, hidden: false, age: "yesterday" },
	],
	"~/.t3/worktrees/trunk": [
		{ name: "t3-5e0d9a11", repository: true, hidden: false, age: "12 min ago" },
	],
	"~/code": [
		{ name: "trunk", repository: true, hidden: false, age: "12 min ago" },
		{ name: "dotfiles", repository: true, hidden: false, age: "4 min ago" },
		{ name: "atlas", repository: true, hidden: false, age: "1 h ago" },
		{ name: "backlog", repository: false, hidden: false, age: "3 days ago" },
	],
	"~/code/backlog": [
		{ name: "boards", repository: true, hidden: false, age: "3 days ago" },
	],
	"~/Documents": [],
	"~/.config": [],
};

export function parentOf(path: string): string {
	const cut = path.lastIndexOf("/");
	return cut === -1 ? path : path.slice(0, cut);
}
