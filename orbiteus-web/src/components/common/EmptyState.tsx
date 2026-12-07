export function EmptyState({ message }: { message: string }) {
  return <p className="text-sm text-zinc-500">{message}</p>;
}

export function ErrorState({ message }: { message: string }) {
  return (
    <div>
      <h1 className="mb-2 text-xl font-semibold">Error</h1>
      <p role="alert" className="text-sm text-red-600">
        {message}
      </p>
    </div>
  );
}

export function LoadingState({ message }: { message: string }) {
  return (
    <div>
      <h1 className="mb-2 text-xl font-semibold">{message}</h1>
    </div>
  );
}
