//! Teste manual: cargo run --example gerar -- dados.json relatorio.xlsx pasta-de-saida
fn main() {
    let a: Vec<String> = std::env::args().collect();
    #[derive(serde::Deserialize)]
    struct Dados { grade: robo::Grade, ac: robo::Acompanhamento }
    let d: Dados = serde_json::from_slice(&std::fs::read(&a[1]).unwrap()).unwrap();
    let original = std::fs::read(&a[2]).ok();
    let (pdf, pags) = robo::pdf_para_imprimir(&d.ac, &d.grade, original.as_deref());
    std::fs::write(format!("{}/teste.pdf", a[3]), pdf).unwrap();
    let xlsx = robo::planilha_sem_stu(original.as_deref(), &d.grade).unwrap();
    std::fs::write(format!("{}/teste.xlsx", a[3]), xlsx).unwrap();
    println!("{pags:?}");
}
