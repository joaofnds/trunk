/** The toolbar button that opens the history of the file a diff shows, back from
 *  the revision shown and through its renames, and closes it while it is
 *  open. */
export interface FileHistoryToggle {
	readonly open: boolean;
	/** Whether the file the history lists is still being read. */
	readonly pending: boolean;
	press(): void;
}
