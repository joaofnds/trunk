export interface MessageToEdit {
	readonly title: string;
	readonly message: string;
}

/** Answers the message the user saved, or null when they gave up on it. */
export type OpenMessageEditor = (
	toEdit: MessageToEdit,
) => Promise<string | null>;
