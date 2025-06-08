use std::vec;

use super::HulkFunction;

pub struct HulkType<'a> {
    pub name: String,
    pub father: Option<&'a HulkType<'a>>,
    pub protocols: Vec<&'a HulkType<'a>>,
    pub functions: Vec<&'a HulkFunction<'a>>,
    pub properties: Vec<(String, &'a HulkType<'a>)>, // Agregado para propiedades
}

impl PartialEq for HulkType<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for HulkType<'_> {}

impl<'a> HulkType<'a> {
    pub fn new(name: String) -> Self {
        Self {
            name,
            father: None,
            protocols: vec![],
            functions: vec![],
            properties: vec![], // Inicializa las propiedades como un vector vacío
        }
    }

    pub fn new_with_father(name: String, father: &'a HulkType) -> Self {
        Self {
            name,
            father: Some(father),
            protocols: vec![],
            functions: vec![],
            properties: vec![], // Inicializa las propiedades como un vector vacío
        }
    }

    pub fn set_father(&mut self, father: Option<&'a HulkType<'a>>) {
        self.father = father;
    }

    pub fn add_protocol(&mut self, protocol: &'a HulkType<'a>) {
        self.protocols.push(protocol);
    }

    pub fn add_function(&mut self, function: &'a HulkFunction<'a>) {
        self.functions.push(function);
    }

    pub fn add_property(&mut self, property: (String, &'a HulkType<'a>)) {
        self.properties.push(property);
    }

    fn get_ancestors(&self) -> Vec<&HulkType> {
        let mut ancestors = vec![];
        if let Some(ref father) = self.father {
            ancestors.push(*father);
            ancestors.extend(father.get_ancestors());
        }
        ancestors
    }

    pub fn is_subtype_of(&self, other: &HulkType) -> bool {
        if self.name == other.name {
            return true;
        }
        if let Some(ref father) = self.father {
            if father.is_subtype_of(other) {
                return true;
            }
        }
        for protocol in &self.protocols {
            if protocol.is_subtype_of(other) {
                return true;
            }
        }
        false
    }

    pub fn minimum_subtype<'b>(a: &'b HulkType, b: &'b HulkType) -> Option<&'b HulkType<'b>> {
        let ancestors_a = a.get_ancestors();
        let ancestors_b = b.get_ancestors();
        for ancestor_a in &ancestors_a {
            for ancestor_b in &ancestors_b {
                if ancestor_a == ancestor_b {
                    return Some(ancestor_a);
                }
            }
        }

        //TODO: protocols

        None
    }
}
