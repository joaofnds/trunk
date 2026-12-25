export interface FileHistoryToggle {
	readonly open: boolean;
	readonly pending: boolean;
	press(): void;
}
