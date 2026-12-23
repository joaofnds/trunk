export interface TabInfo extends PersistedTab {
	dirty: boolean;
}

export interface PersistedTab {
	id: string;
	repoPath: string | null;
	repoName: string;
	/** The placeholder created when no repository or requested blank tab remains. */
	fallback?: true;
}

export function createTabId(): string {
	return crypto.randomUUID();
}
