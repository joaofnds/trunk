export interface FormField {
	readonly key: string;
	readonly label: string;
	readonly placeholder?: string;
	readonly multiline?: boolean;
	readonly required?: boolean;
	readonly defaultValue?: string;
}

export interface FormRequest {
	readonly title: string;
	readonly confirmLabel: string;
	readonly fields: readonly FormField[];
	readonly onsubmit: (
		values: Readonly<Record<string, string>>,
	) => Promise<void>;
}
