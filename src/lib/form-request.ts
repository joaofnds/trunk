export interface FormField {
	readonly key: string;
	readonly label: string;
	readonly placeholder?: string;
	readonly multiline?: boolean;
	readonly required?: boolean;
	readonly defaultValue?: string;
}

/** A short form to put in front of the user, and what to do with its answers. */
export interface FormRequest {
	readonly title: string;
	readonly confirmLabel: string;
	readonly fields: readonly FormField[];
	readonly onsubmit: (
		values: Readonly<Record<string, string>>,
	) => Promise<void>;
}
