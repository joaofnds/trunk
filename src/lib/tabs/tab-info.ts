export interface TabInfo {
	readonly id: string;
	readonly repoPath: string | null;
	readonly repoName: string;
	readonly fallback?: true;
}
