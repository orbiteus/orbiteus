export function EmptyState({ message }: { message: string }) {
  return (
    <div className="rounded-lg border border-dashed border-zinc-200 bg-zinc-50 px-6 py-10 text-center">
      <p className="text-sm text-zinc-500">{message}</p>
    </div>
  );
}

export function ErrorState({ message }: { message: string }) {
  return (
    <div className="rounded-lg border border-red-200 bg-red-50 px-4 py-3">
      <p role="alert" className="text-sm text-red-700">
        {message}
      </p>
    </div>
  );
}

export function LoadingState({ message }: { message: string }) {
  return (
    <div className="rounded-lg border border-zinc-200 bg-zinc-50 px-6 py-10 text-center" aria-busy="true">
      <p className="text-sm text-zinc-500">{message}</p>
    </div>
  );
}
