export default function Avatar({
  name,
  shade = 'creative',
  small = false,
}: {
  name: string;
  shade?: string;
  small?: boolean;
}) {
  return (
    <span className={small ? 'avatar small' : 'avatar'} data-shade={shade} aria-hidden="true">
      {name[0] ?? '?'}
    </span>
  );
}
