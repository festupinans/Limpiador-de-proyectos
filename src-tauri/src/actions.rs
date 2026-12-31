//! Acciones de git que cambian el repositorio: commit, subir, bajar y ramas.
//!
//! Ninguna fuerza nada: si git se niega para proteger trabajo, se informa.

use crate::git::{
    Change, ChangedFileRef, GitError, Output, Result, execute, execute_with, root, run, status,
};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Holgado: puede incluir un inicio de sesión en el navegador, archivos
/// grandes o las comprobaciones que el proyecto ejecuta antes de un commit.
const ACTION_TIMEOUT: Duration = Duration::from_secs(30 * 60);
const MAX_OUTPUT: usize = 10_000;

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Branches {
    pub local: Vec<String>,
    /// Ramas del servidor que aún no existen aquí, como `origin/idea`.
    pub remote: Vec<String>,
}

pub(crate) fn act(root: &Path, args: &[&str]) -> Result<()> {
    check(execute(root, args, MAX_OUTPUT, ACTION_TIMEOUT)?)
}

pub(crate) fn check(out: Output) -> Result<()> {
    if out.code == Some(0) {
        return Ok(());
    }
    Err(if out.stderr.is_empty() {
        explain(String::from_utf8_lossy(&out.stdout).trim())
    } else {
        explain(&out.stderr)
    })
}

/// Reconoce los fallos más comunes para poder decir qué hacer.
pub fn explain(message: &str) -> GitError {
    let has = |texts: &[&str]| texts.iter().any(|t| message.contains(t));
    if has(&["auto-detection is disabled", "empty ident name"]) {
        GitError::Identity
    } else if has(&[
        "during a merge",
        "during a cherry-pick",
        "during a rebase",
        "have not concluded your merge",
        "unmerged files",
        "while merging",
        "while rebasing",
        "while cherry-picking",
    ]) {
        GitError::Unfinished
    } else if has(&["would be overwritten by"]) {
        GitError::LocalChanges
    } else if has(&["non-fast-forward", "(fetch first)"]) {
        GitError::Rejected
    } else if has(&[
        "Authentication failed",
        "could not read Username",
        "could not read Password",
        "Permission denied (",
        "Host key verification failed",
        "Repository not found",
        "error: 401",
        "error: 403",
    ]) {
        GitError::Auth(message.to_string())
    } else if has(&[
        "Could not resolve host",
        "Failed to connect",
        "Could not connect",
        "Connection timed out",
        "Connection refused",
        "Network is unreachable",
    ]) {
        GitError::Network(message.to_string())
    } else {
        GitError::Failed(message.to_string())
    }
}

/// Hace un commit solo con los archivos elegidos, tal como están en la carpeta.
/// Lo que el usuario haya preparado en otros archivos sigue preparado.
pub fn commit(project: &Path, message: &str, files: &[ChangedFileRef]) -> Result<()> {
    let root = root(project)?;
    let list = |paths: Vec<&str>| paths.join("\0").into_bytes();
    // Los nombres van por la entrada estándar: así no hay límite de longitud
    // ni se confunden con opciones o patrones.
    let with_files = |args: &[&str], paths: &[u8]| {
        let fixed: &[&str] = &["--pathspec-from-file=-", "--pathspec-file-nul"];
        let args = [&["--literal-pathspecs"], args, fixed].concat();
        execute_with(&root, &args, Some(paths), MAX_OUTPUT, ACTION_TIMEOUT).and_then(check)
    };

    let new = list(
        files
            .iter()
            .filter(|f| f.untracked)
            .map(|f| f.path.as_str())
            .collect(),
    );
    let all = list(
        files
            .iter()
            .flat_map(|f| [Some(f.path.as_str()), f.from.as_deref()])
            .flatten()
            .collect(),
    );
    if all.is_empty() {
        return Err(GitError::Failed("sin archivos".into()));
    }
    let message = format!("--message={message}");
    let result = (|| {
        if !new.is_empty() {
            // Solo anuncia los archivos nuevos; `commit --only` guarda su contenido.
            with_files(&["add", "--intent-to-add"], &new)?;
        }
        with_files(&["commit", "--quiet", "--only", &message], &all)
    })();
    if result.is_err() && !new.is_empty() {
        // El commit falló: los archivos nuevos vuelven a quedar sin agregar.
        let undo: &[&str] = if has_ref(&root, "HEAD") {
            &["reset", "--quiet"]
        } else {
            &["rm", "--cached", "--force", "--quiet"]
        };
        let _ = with_files(undo, &new);
    }
    result
}

/// Deja los archivos como en el último commit.
///
/// Lo que hay ahora en la carpeta pasa antes por `trash`: si no se puede
/// guardar, ese archivo no cambia. Sirve también para archivos nuevos.
pub fn discard(
    project: &Path,
    paths: &[String],
    trash: impl Fn(&Path) -> std::result::Result<(), String>,
) -> Result<()> {
    // Se vuelve a leer el estado: así solo se aceptan archivos con cambios.
    let status = status(project)?;
    let mut files = Vec::new();
    for path in paths {
        let file = status.files.iter().find(|f| &f.path == path);
        let file = file.ok_or_else(|| GitError::Failed(path.clone()))?;
        if file.change == Change::Conflicted {
            return Err(GitError::Unfinished);
        }
        // Unir los tramos da a Windows las barras que espera su papelera.
        let full: PathBuf = status.root.join(path).components().collect();
        let kind = fs::symlink_metadata(&full);
        if kind.as_ref().is_ok_and(|m| m.is_dir()) {
            // Un repositorio dentro de otro: tiene su propio trabajo.
            return Err(GitError::Failed(path.clone()));
        }
        files.push((file, full, kind.is_ok()));
    }
    for (file, full, exists) in files {
        if exists {
            trash(&full).map_err(GitError::Trash)?;
        }
        if file.change == Change::Untracked {
            continue;
        }
        let mut args = vec!["--literal-pathspecs"];
        if status.has_commits {
            args.extend(["restore", "--source=HEAD", "--staged", "--worktree", "--"]);
        } else {
            args.extend(["rm", "--cached", "--force", "--quiet", "--"]);
        }
        args.push(&file.path);
        args.extend(file.from.as_deref());
        act(&status.root, &args)?;
    }
    Ok(())
}

pub(crate) fn has_ref(root: &Path, name: &str) -> bool {
    run(root, &["rev-parse", "--verify", "--quiet", name]).is_ok()
}

/// Sube la rama actual. La primera vez la crea en el servidor.
pub fn push(project: &Path) -> Result<()> {
    let status = status(project)?;
    let (root, Some(branch)) = (&status.root, &status.branch) else {
        return Err(GitError::Failed("sin rama activa".into()));
    };
    let config = |key: &str| {
        run(
            root,
            &["config", "--get", &format!("branch.{branch}.{key}")],
        )
        .ok()
        .map(|v| v.trim_end().to_string())
    };
    // Se nombra el destino exacto: la configuración podría subir otras ramas.
    if let (Some(remote), Some(target)) = (config("remote"), config("merge")) {
        let refspec = format!("refs/heads/{branch}:{target}");
        return act(root, &["push", "--quiet", "--", &remote, &refspec]);
    }
    let remotes = run(root, &["remote"])?;
    let remote = remotes
        .lines()
        .find(|r| *r == "origin")
        .or(remotes.lines().next())
        .ok_or_else(|| GitError::Failed("sin remoto".into()))?;
    let refspec = format!("refs/heads/{branch}:refs/heads/{branch}");
    act(
        root,
        &["push", "--quiet", "--set-upstream", "--", remote, &refspec],
    )
}

/// Consulta el servidor y trae sus commits a la rama actual. Si no se pueden
/// combinar sin conflictos, deja todo como estaba, salvo que `keep_conflicts`
/// pida dejar la combinación abierta para resolverla.
pub fn pull(project: &Path, keep_conflicts: bool) -> Result<()> {
    crate::git::fetch(project)?;
    let status = status(project)?;
    let root = &status.root;
    if status.behind == 0 {
        return Ok(());
    }
    if has_ref(root, "MERGE_HEAD") {
        return Err(GitError::Unfinished);
    }
    if status.ahead == 0 {
        return act(root, &["merge", "--quiet", "--ff-only", "@{upstream}"]);
    }
    crate::merge::require_clean(root)?;
    let merge = ["merge", "--quiet", "--ff", "--no-edit", "@{upstream}"];
    let result = act(root, &merge);
    if result.is_ok() || !has_ref(root, "MERGE_HEAD") {
        return result;
    }
    if keep_conflicts {
        return Ok(());
    }
    let conflicts = run(root, &["diff", "--name-only", "--diff-filter=U"])?;
    act(root, &["merge", "--abort"])?;
    if conflicts.is_empty() {
        result
    } else {
        Err(GitError::Conflicts(conflicts.trim_end().to_string()))
    }
}

pub fn branches(project: &Path) -> Result<Branches> {
    let root = root(project)?;
    let list = |space: &str, format: &str| -> Result<Vec<String>> {
        let text = run(&root, &["for-each-ref", format, space])?;
        Ok(text.lines().map(str::to_string).collect())
    };
    let local = list("refs/heads", "--format=%(refname:lstrip=2)")?;
    // `origin/HEAD` solo apunta a otra rama.
    let remote = list(
        "refs/remotes",
        "--format=%(if)%(symref)%(then)%(else)%(refname:lstrip=2)%(end)",
    )?
    .into_iter()
    .filter(|name| {
        name.split_once('/')
            .is_some_and(|(_, branch)| !local.iter().any(|l| l == branch))
    })
    .collect();
    Ok(Branches { local, remote })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SwitchTo {
    Local,
    /// Crea una rama local que sigue a la del servidor.
    Remote,
    New,
}

pub fn switch(project: &Path, branch: &str, to: SwitchTo) -> Result<()> {
    let root = root(project)?;
    // También rechaza los nombres que empiezan por `-`.
    let full = format!("refs/heads/{branch}");
    if branch.starts_with('-') || run(&root, &["check-ref-format", &full]).is_err() {
        return Err(GitError::BranchName);
    }
    match to {
        SwitchTo::Local => act(&root, &["switch", "--quiet", "--no-guess", branch]),
        SwitchTo::Remote => act(&root, &["switch", "--quiet", "--track", branch]),
        SwitchTo::New if has_ref(&root, &full) => Err(GitError::BranchExists),
        SwitchTo::New => act(&root, &["switch", "--quiet", "--create", branch]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::history;
    use crate::testing::{Tree, git, with_remote};

    fn identity(dir: &Path) {
        git(dir, &["config", "user.name", "Prueba"]);
        git(dir, &["config", "user.email", "prueba@example.com"]);
        git(dir, &["config", "commit.gpgsign", "false"]);
    }

    /// Un servidor y dos copias en las que ya se puede hacer commit.
    fn copies() -> (Tree, std::path::PathBuf, std::path::PathBuf) {
        let (t, a, b) = with_remote();
        identity(&a);
        identity(&b);
        (t, a, b)
    }

    fn write(dir: &Path, name: &str, text: &str) {
        fs::write(dir.join(name), text).unwrap();
    }

    fn read(dir: &Path, name: &str) -> String {
        fs::read_to_string(dir.join(name)).unwrap()
    }

    /// Los cambios actuales, listos para elegir.
    fn pending(dir: &Path) -> Vec<ChangedFileRef> {
        status(dir)
            .unwrap()
            .files
            .into_iter()
            .map(|f| ChangedFileRef {
                untracked: f.change == crate::git::Change::Untracked,
                path: f.path,
                from: f.from,
            })
            .collect()
    }

    fn only(dir: &Path, names: &[&str]) -> Vec<ChangedFileRef> {
        let mut files = pending(dir);
        files.retain(|f| names.contains(&f.path.as_str()));
        files
    }

    fn commit_everything(dir: &Path, message: &str) {
        commit(dir, message, &pending(dir)).unwrap();
    }

    #[test]
    fn commits_only_the_chosen_files() {
        let (_t, a, _) = copies();
        write(&a, "uno.txt", "cambiado\n");
        write(&a, "raro [1] ñ.txt", "nuevo\n");
        write(&a, "preparado.txt", "después\n");
        write(&a, "suelto.txt", "después\n");
        git(&a, &["add", "preparado.txt"]);

        let files = only(&a, &["uno.txt", "raro [1] ñ.txt"]);
        commit(&a, "# Título\n\ndetalle", &files).unwrap();

        let names = git(
            &a,
            &[
                "-c",
                "core.quotepath=false",
                "show",
                "--format=%B",
                "--name-only",
            ],
        );
        let lines: Vec<_> = names.lines().filter(|l| !l.is_empty()).collect();
        assert_eq!(lines, ["# Título", "detalle", "raro [1] ñ.txt", "uno.txt"]);
        let left = git(&a, &["status", "--porcelain"]);
        assert_eq!(left, "A  preparado.txt\n?? suelto.txt\n");
    }

    #[test]
    fn commits_deletions_and_renames() {
        let (_t, a, _) = copies();
        write(&a, "dos.txt", &"línea\n".repeat(20));
        commit_everything(&a, "dos");
        fs::remove_file(a.join("uno.txt")).unwrap();
        git(&a, &["mv", "dos.txt", "tres.txt"]);
        commit_everything(&a, "mover y borrar");
        assert_eq!(git(&a, &["ls-files"]), "tres.txt\n");
        assert_eq!(status(&a).unwrap().file_count, 0);
    }

    #[test]
    fn commits_before_the_first_commit() {
        let t = Tree::new();
        git(t.root(), &["init", "-q", "-b", "main"]);
        identity(t.root());
        write(t.root(), "a.txt", "hola\n");
        commit_everything(t.root(), "primero");
        assert_eq!(history(t.root()).unwrap()[0].subject, "primero");
    }

    #[test]
    fn a_failed_commit_leaves_new_files_as_they_were() {
        let (_t, a, _) = copies();
        write(&a, "nuevo.txt", "x\n");
        git(&a, &["config", "user.email", ""]);
        git(&a, &["config", "user.name", ""]);
        assert_eq!(commit(&a, "no", &pending(&a)), Err(GitError::Identity));
        assert_eq!(git(&a, &["status", "--porcelain"]), "?? nuevo.txt\n");

        let t = Tree::new();
        git(t.root(), &["init", "-q"]);
        write(t.root(), "a.txt", "hola\n");
        git(t.root(), &["config", "user.name", ""]);
        assert!(commit(t.root(), "no", &pending(t.root())).is_err());
        assert_eq!(git(t.root(), &["status", "--porcelain"]), "?? a.txt\n");
    }

    #[test]
    fn discarding_keeps_a_copy_and_restores_the_last_commit() {
        let (t, a, _) = copies();
        write(&a, "mover.txt", &"línea\n".repeat(20));
        write(&a, "borrar.txt", "borrar\n");
        commit_everything(&a, "base");
        write(&a, "uno.txt", "trabajo\n");
        write(&a, "raro [1] ñ.txt", "nuevo\n");
        write(&a, "preparado.txt", "preparado\n");
        write(&a, "otro.txt", "no se toca\n");
        git(&a, &["add", "preparado.txt", "uno.txt"]);
        git(&a, &["mv", "mover.txt", "movido.txt"]);
        fs::remove_file(a.join("borrar.txt")).unwrap();

        t.dir("papelera");
        let trash = |path: &Path| {
            let copy = t.path("papelera").join(path.file_name().unwrap());
            fs::rename(path, copy).map_err(|e| e.to_string())
        };
        let names = [
            "uno.txt",
            "raro [1] ñ.txt",
            "preparado.txt",
            "movido.txt",
            "borrar.txt",
        ];
        discard(&a, &names.map(String::from), trash).unwrap();

        assert_eq!(git(&a, &["status", "--porcelain"]), "?? otro.txt\n");
        assert_eq!(read(&a, "uno.txt"), "uno\n");
        assert!(a.join("mover.txt").is_file() && a.join("borrar.txt").is_file());
        let kept = t.path("papelera");
        assert_eq!(read(&kept, "uno.txt"), "trabajo\n");
        assert_eq!(read(&kept, "raro [1] ñ.txt"), "nuevo\n");
        assert_eq!(read(&kept, "preparado.txt"), "preparado\n");
    }

    #[test]
    fn discarding_changes_nothing_without_a_copy() {
        let (_t, a, _) = copies();
        write(&a, "uno.txt", "trabajo\n");
        let fail = |_: &Path| Err("llena".to_string());
        let uno = ["uno.txt".to_string()];
        assert_eq!(
            discard(&a, &uno, fail),
            Err(GitError::Trash("llena".into()))
        );
        assert_eq!(read(&a, "uno.txt"), "trabajo\n");

        let never = |_: &Path| -> std::result::Result<(), String> { panic!("no se toca") };
        for bad in ["../b/uno.txt", ".git/config", "nada.txt"] {
            assert!(discard(&a, &[bad.to_string()], never).is_err());
        }
        // Un repositorio dentro de otro no se envía a la papelera.
        fs::create_dir(a.join("dentro")).unwrap();
        git(&a.join("dentro"), &["init", "-q"]);
        write(&a.join("dentro"), "x.txt", "x\n");
        assert!(discard(&a, &["dentro/".to_string()], never).is_err());
    }

    #[test]
    fn discards_before_the_first_commit() {
        let t = Tree::new();
        git(t.root(), &["init", "-q"]);
        write(t.root(), "a.txt", "hola\n");
        git(t.root(), &["add", "a.txt"]);
        let trash = |p: &Path| fs::remove_file(p).map_err(|e| e.to_string());
        discard(t.root(), &["a.txt".to_string()], trash).unwrap();
        assert_eq!(status(t.root()).unwrap().file_count, 0);
    }

    #[test]
    fn pushes_and_pulls() {
        let (_t, a, b) = copies();
        write(&a, "uno.txt", "de a\n");
        commit_everything(&a, "de a");
        push(&a).unwrap();
        assert_eq!(status(&a).unwrap().ahead, 0);

        // Un cambio sin commit en otro archivo no impide bajar.
        write(&b, "notas.txt", "mías\n");
        pull(&b, false).unwrap();
        assert_eq!(read(&b, "uno.txt"), "de a\n");
        assert_eq!(read(&b, "notas.txt"), "mías\n");
        pull(&b, false).unwrap();
    }

    #[test]
    fn pushes_only_the_current_branch() {
        let (t, a, _) = copies();
        switch(&a, "idea/nueva", SwitchTo::New).unwrap();
        git(&a, &["branch", "privada"]);
        git(&a, &["config", "push.default", "matching"]);
        push(&a).unwrap();
        assert_eq!(status(&a).unwrap().upstream.unwrap(), "origin/idea/nueva");
        write(&a, "x.txt", "x\n");
        commit_everything(&a, "x");
        push(&a).unwrap();
        assert_eq!(status(&a).unwrap().ahead, 0);
        let list = ["for-each-ref", "--format=%(refname:short)"];
        assert_eq!(
            git(&t.path("servidor"), &list),
            "idea/nueva
main
"
        );
    }

    #[test]
    fn never_overwrites_commits_on_the_server() {
        let (_t, a, b) = copies();
        write(&a, "de-a.txt", "a\n");
        commit_everything(&a, "de a");
        push(&a).unwrap();
        write(&b, "de-b.txt", "b\n");
        commit_everything(&b, "de b");
        assert_eq!(push(&b), Err(GitError::Rejected));

        // Sin conflictos, bajar combina los dos y luego se puede subir.
        pull(&b, false).unwrap();
        assert!(b.join("de-a.txt").is_file() && b.join("de-b.txt").is_file());
        push(&b).unwrap();
    }

    #[test]
    fn a_pull_that_cannot_finish_changes_nothing() {
        let (_t, a, b) = copies();
        write(&a, "uno.txt", "de a\n");
        commit_everything(&a, "de a");
        push(&a).unwrap();

        // Un cambio sin commit en el mismo archivo.
        write(&b, "uno.txt", "sin guardar\n");
        assert_eq!(pull(&b, false), Err(GitError::LocalChanges));
        assert_eq!(read(&b, "uno.txt"), "sin guardar\n");

        // Un commit propio que choca con el del servidor.
        commit_everything(&b, "de b");
        let before = git(&b, &["rev-parse", "HEAD"]);
        assert_eq!(pull(&b, false), Err(GitError::Conflicts("uno.txt".into())));
        assert_eq!(read(&b, "uno.txt"), "sin guardar\n");
        assert_eq!(git(&b, &["rev-parse", "HEAD"]), before);
        assert_eq!(status(&b).unwrap().file_count, 0);

        // Si se pide, los conflictos quedan abiertos para resolverlos.
        pull(&b, true).unwrap();
        assert!(status(&b).unwrap().merging);
        crate::merge::abort(&b).unwrap();

        // Commits distintos y, además, trabajo sin commit.
        write(&b, "uno.txt", "otra vez\n");
        assert_eq!(pull(&b, false), Err(GitError::LocalChanges));
        assert_eq!(read(&b, "uno.txt"), "otra vez\n");
    }

    #[test]
    fn respects_a_merge_the_user_started() {
        let (_t, a, b) = copies();
        write(&a, "uno.txt", "de a\n");
        commit_everything(&a, "de a");
        push(&a).unwrap();
        write(&b, "uno.txt", "de b\n");
        commit_everything(&b, "de b");
        git(&b, &["fetch", "-q"]);
        assert!(crate::testing::try_git(&b, &["merge", "origin/main"]).is_err());
        assert_eq!(pull(&b, false), Err(GitError::Unfinished));
        assert_eq!(commit(&b, "x", &pending(&b)), Err(GitError::Unfinished));
        assert!(has_ref(&b, "MERGE_HEAD"));
    }

    #[test]
    fn lists_and_switches_branches() {
        let (_t, a, b) = copies();
        switch(&a, "idea", SwitchTo::New).unwrap();
        write(&a, "uno.txt", "idea\n");
        commit_everything(&a, "idea");
        push(&a).unwrap();
        assert_eq!(
            switch(&a, "idea", SwitchTo::New),
            Err(GitError::BranchExists)
        );

        git(&b, &["fetch", "-q"]);
        let list = branches(&b).unwrap();
        assert_eq!(list.local, ["main"]);
        assert_eq!(list.remote, ["origin/idea"]);
        switch(&b, "origin/idea", SwitchTo::Remote).unwrap();
        let now = status(&b).unwrap();
        assert_eq!(now.branch.as_deref(), Some("idea"));
        assert_eq!(now.upstream.as_deref(), Some("origin/idea"));

        // Cambiar de rama no pisa el trabajo sin commit.
        write(&b, "uno.txt", "sin guardar\n");
        assert_eq!(
            switch(&b, "main", SwitchTo::Local),
            Err(GitError::LocalChanges)
        );
        assert_eq!(read(&b, "uno.txt"), "sin guardar\n");
        for bad in ["-f", "--detach", "con espacio", "a..b", ""] {
            assert_eq!(switch(&b, bad, SwitchTo::New), Err(GitError::BranchName));
        }
    }

    #[test]
    fn explains_access_and_network_errors() {
        let auth =
            "fatal: could not read Username for 'https://github.com': terminal prompts disabled";
        assert!(matches!(explain(auth), GitError::Auth(_)));
        let key = "git@gitlab.com: Permission denied (publickey).";
        assert!(matches!(explain(key), GitError::Auth(_)));
        let network = "fatal: unable to access 'https://x/': Could not resolve host: x";
        assert!(matches!(explain(network), GitError::Network(_)));
        assert!(matches!(explain("otra cosa"), GitError::Failed(_)));
    }
}
