const ICONS = [
  [/^\S+\.lis$/, "lis"],
  [/^go\.mod$/, "go"],
];

const iconFor = (node) => {
  if (node.tagName !== "li") return undefined;
  const [name] = (node.children[0]?.value ?? "").trim().split(/\s/);
  return ICONS.find(([pattern]) => pattern.test(name))?.[1];
};

export const fileIcon = () => (tree) => {
  const walk = (node, inFileTree) => {
    const icon = inFileTree && iconFor(node);
    if (icon) node.properties = { ...node.properties, dataFileIcon: icon };
    for (const child of node.children ?? []) {
      walk(child, inFileTree || node.name === "FileTree");
    }
  };
  walk(tree, false);
};
