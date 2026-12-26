export const guide = (first: string, second: string) =>
	`# Guide\n\n## Deployment\n\n${first}\n\n${second}\n\n## Resources\n\nSee the runbook.\n`;

export const frontMatterGuide = (paragraph: string) =>
	`---\ntitle: Guide\n---\n## Deployment\n${paragraph}\n\n## Resources\n\nSee the runbook.\n`;

export const checklist = (items: string) =>
	`# Checklist\n\n${items}\n\nSee the runbook.\n`;
