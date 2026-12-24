export interface TabInfo {
	readonly id: string;
	readonly repoPath: string | null;
	readonly repoName: string;
	/** The placeholder created when no repository or requested blank tab remains. */
	readonly fallback?: true;
}

export function createTabId(): string {
	return crypto.randomUUID();
}
