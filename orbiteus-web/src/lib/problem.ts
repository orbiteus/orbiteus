export type ApiProblem = {
  type?: string;
  title?: string;
  status: number;
  detail?: string;
  code?: string;
  errors?: { pointer: string; message: string }[];
};

export function toProblem(error: unknown): ApiProblem {
  if (error && typeof error === "object") {
    const rec = error as Record<string, unknown>;
    const status = typeof rec.status === "number" ? rec.status : 0;
    if (status || rec.code || rec.title || rec.detail) {
      return {
        type: typeof rec.type === "string" ? rec.type : undefined,
        title: typeof rec.title === "string" ? rec.title : undefined,
        status,
        detail: typeof rec.detail === "string" ? rec.detail : undefined,
        code: typeof rec.code === "string" ? rec.code : undefined,
        errors: Array.isArray(rec.errors)
          ? (rec.errors as ApiProblem["errors"])
          : undefined,
      };
    }
  }
  return { status: 0, title: "Unknown error", detail: String(error) };
}

export function isConflict(problem: ApiProblem): boolean {
  return problem.status === 412 || problem.code === "precondition.failed";
}

export const CONFLICT_MESSAGE = "This record was changed by someone else";
